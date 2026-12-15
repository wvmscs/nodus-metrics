// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! `nodus-metrics-collector`: receives the voluntary reports of B2 nodes and keeps only
//! weekly totals.
//!
//! 1. It reads, on Nostr relays, the gift wraps (NIP-59, kind 1059) addressed to its key.
//! 2. It opens each one, checks the rumor (kind 9420, proof of work, closed values), adds
//!    it to the totals of its week, and forgets it. It keeps the identifier of the gift
//!    wrap for 3 weeks only, to count a report seen on several relays once.
//! 3. Every minute it sends the totals of the last complete week to the private
//!    supervision (remote write). A value leaves only when it reaches `--min` reports.
//!
//! Its secret key comes from the environment only (`NM_COLLECTOR_SECRET`).

mod report;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use chrono::{Datelike, Utc};
use clap::Parser;
use futures::StreamExt;
use nodus_metrics_agent::remote;
use nostr_sdk::prelude::*;
use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn};

use crate::report::{Report, Week, FIELDS, POW_BITS, RUMOR_KIND};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const COMMIT: &str = env!("NM_COMMIT");

#[derive(Parser)]
#[command(name = "nodus-metrics-collector", version = env!("NM_VERSION_TEXT"), about)]
struct Cli {
    /// The relays to read, separated by commas (`wss://…`).
    #[arg(long, env = "NM_COLLECTOR_RELAYS", value_delimiter = ',')]
    relays: Vec<String>,
    /// A SOCKS proxy to reach the relays, e.g. `socks5h://[::1]:9050` (Tor). Optional.
    #[arg(long, env = "NM_COLLECTOR_PROXY")]
    proxy: Option<String>,
    /// The file of the totals.
    #[arg(long, env = "NM_COLLECTOR_STATE", default_value = "/data/totals.json")]
    state: PathBuf,
    /// The remote write address of the private supervision.
    #[arg(long, env = "NM_COLLECTOR_SEND_URL")]
    send_url: String,
    /// The smallest number of reports behind a value that leaves (decision D12).
    #[arg(long, env = "NM_COLLECTOR_MIN", default_value_t = 20.0)]
    min: f64,
    /// Prints the public key of the collector (to put in the settings of B2), and exits.
    #[arg(long)]
    show_key: bool,
}

/// What the collector keeps on disk.
#[derive(Default, Serialize, Deserialize)]
struct State {
    /// Totals by ISO week (`2026-W49`). Three weeks at most.
    weeks: BTreeMap<String, Week>,
    /// Identifiers of the gift wraps already counted, with their week.
    seen: HashMap<String, String>,
}

fn iso_week(d: chrono::NaiveDate) -> String {
    let w = d.iso_week();
    format!("{:04}-W{:02}", w.year(), w.week())
}

impl State {
    fn load(path: &PathBuf) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    fn save(&self, path: &PathBuf) -> Result<()> {
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec(self)?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    /// Keeps the current week and the two before it.
    fn prune(&mut self) {
        let today = Utc::now().date_naive();
        let keep: Vec<String> = (0..3)
            .map(|i| iso_week(today - chrono::Days::new(7 * i)))
            .collect();
        self.weeks.retain(|w, _| keep.contains(w));
        self.seen.retain(|_, w| keep.contains(w));
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env("NM_COLLECTOR_LOG")
                .unwrap_or_else(|_| "info".into()),
        )
        .with_target(false)
        .init();
    let cli = Cli::parse();
    let secret = std::env::var("NM_COLLECTOR_SECRET").unwrap_or_default();
    if secret.is_empty() {
        bail!("NM_COLLECTOR_SECRET is empty (nsec or hex)");
    }
    let keys = Keys::parse(&secret).context("NM_COLLECTOR_SECRET")?;
    if cli.show_key {
        println!("{}", keys.public_key().to_bech32()?);
        return Ok(());
    }
    if cli.relays.is_empty() {
        bail!("NM_COLLECTOR_RELAYS is empty");
    }
    let token = std::env::var("NODUS_METRICS_TOKEN").unwrap_or_default();

    // wss:// needs a rustls CryptoProvider.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let mut builder = Client::builder();
    if let Some(p) = cli.proxy.as_deref().filter(|p| !p.is_empty()) {
        let addr: std::net::SocketAddr = p
            .trim_start_matches("socks5h://")
            .trim_start_matches("socks5://")
            .trim_end_matches('/')
            .parse()
            .context("NM_COLLECTOR_PROXY: socks5h://address:port")?;
        builder = builder.proxy(Proxy::custom(move |_| Some(addr)));
    }
    let client = builder.build();
    for r in &cli.relays {
        client
            .add_relay(r.trim())
            .await
            .with_context(|| format!("relay {r}"))?;
    }
    client.connect().await;
    let since = Timestamp::now() - Duration::from_secs(9 * 86400);
    let filter = Filter::new()
        .kind(Kind::GiftWrap)
        .pubkey(keys.public_key())
        .since(since);
    client.subscribe(filter).await?;
    info!(
        key = %keys.public_key().to_bech32()?,
        relays = cli.relays.len(),
        "nodus-metrics-collector {VERSION} {COMMIT} started"
    );

    let mut state = State::load(&cli.state);
    let http = reqwest::Client::builder().no_proxy().build()?;
    let mut notes = client.notifications();
    let mut tick = tokio::time::interval(Duration::from_secs(60));
    loop {
        tokio::select! {
            n = notes.next() => {
                let Some(ClientNotification::Event { event, .. }) = n else { continue };
                match take(&keys, &event, &mut state) {
                    Ok(true) => debug!("report counted"),
                    Ok(false) => {}
                    Err(e) => debug!("refused: {e:#}"),
                }
            }
            _ = tick.tick() => {
                state.prune();
                if let Err(e) = state.save(&cli.state) {
                    warn!("totals not saved: {e:#}");
                }
                if let Err(e) = send(&http, &cli, &token, &state).await {
                    warn!("totals not sent: {e:#}");
                }
            }
            _ = tokio::signal::ctrl_c() => {
                state.save(&cli.state)?;
                return Ok(());
            }
        }
    }
}

/// Checks one gift wrap and adds its report. `Ok(false)`: already counted.
fn take(keys: &Keys, event: &Event, state: &mut State) -> Result<bool> {
    let id = event.id.to_hex();
    if state.seen.contains_key(&id) {
        return Ok(false);
    }
    let gift = UnwrappedGift::from_gift_wrap(keys, event)?;
    let rumor = gift.rumor;
    if rumor.kind != Kind::Custom(RUMOR_KIND) {
        bail!("kind {}", rumor.kind);
    }
    // NIP-13: the rumor commits to its difficulty and reaches it.
    let committed = rumor.tags.iter().any(|t| {
        let s = t.as_slice();
        s.first().map(String::as_str) == Some("nonce")
            && s.get(2).and_then(|d| d.parse::<u8>().ok()).unwrap_or(0) >= POW_BITS
    });
    if !committed || !rumor.compute_id().check_pow(POW_BITS) {
        bail!("proof of work below {POW_BITS} bits");
    }
    let report = Report::parse(&rumor.content)?;
    let today = Utc::now().date_naive();
    let current = iso_week(today);
    let previous = iso_week(today - chrono::Days::new(7));
    if report.week != current && report.week != previous {
        bail!("week {}", report.week);
    }
    state
        .weeks
        .entry(report.week.clone())
        .or_default()
        .add(&report);
    state.seen.insert(id, report.week);
    Ok(true)
}

/// The series of the last complete week, at the minimum only.
fn series(state: &State, min: f64, ts: i64) -> Vec<remote::TimeSeries> {
    let mut out = vec![remote::series(
        "nodus_metrics_collector_build_info",
        &[
            ("version".into(), VERSION.into()),
            ("commit".into(), COMMIT.into()),
        ],
        1.0,
        ts,
    )];
    let last = iso_week(Utc::now().date_naive() - chrono::Days::new(7));
    let Some(w) = state.weeks.get(&last) else {
        return out;
    };
    if (w.n as f64) < min {
        return out;
    }
    out.push(remote::series("b2_usage_reports", &[], w.n as f64, ts));
    let mut push = |name: &str, label: Option<(&str, &str)>, value: f64| {
        if value >= min {
            let labels: Vec<(String, String)> = label
                .map(|(k, v)| vec![(k.to_string(), v.to_string())])
                .unwrap_or_default();
            out.push(remote::series(name, &labels, value.round(), ts));
        }
    };
    for (field, values) in FIELDS {
        for v in values {
            let e = w.estimated(field, v);
            match field {
                "platform" => push("b2_usage_platform", Some(("platform", v)), e),
                "tor" if *v == "on" => push("b2_usage_tor_on", None, e),
                "ble" | "nostr" | "direct" if *v == "yes" => {
                    push("b2_usage_transport", Some(("transport", field)), e)
                }
                "peers" => push("b2_usage_peers", Some(("class", v)), e),
                "messages" => push("b2_usage_messages", Some(("class", v)), e),
                "relays_reachable" => push("b2_usage_relays_reachable", Some(("class", v)), e),
                "energy" => push("b2_usage_energy", Some(("mode", v)), e),
                _ => {}
            }
        }
    }
    for v in w.versions() {
        push(
            "b2_usage_version",
            Some(("version", v)),
            w.estimated("version", v),
        );
    }
    out
}

async fn send(http: &reqwest::Client, cli: &Cli, token: &str, state: &State) -> Result<()> {
    let ts = Utc::now().timestamp_millis();
    let mut req = http
        .post(&cli.send_url)
        .timeout(Duration::from_secs(20))
        .header("Content-Type", "application/x-protobuf")
        .header("Content-Encoding", "snappy")
        .header("X-Prometheus-Remote-Write-Version", "0.1.0")
        .body(remote::encode(series(state, cli.min, ts)));
    if !token.is_empty() {
        req = req.bearer_auth(token);
    }
    let status = req.send().await?.status();
    if !status.is_success() {
        bail!("HTTP {status}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a gift wrap as a B2 node does (docs/usage-report.md).
    fn wrap(collector: &Keys, content: &str, bits: u8) -> Event {
        use nostr::nips::nip13::{PowAdapter, SingleThreadPow};
        use nostr::nips::nip59::GiftWrapBuilder;
        let sender = Keys::generate();
        let rumor = EventBuilder::new(Kind::Custom(RUMOR_KIND), content)
            .finalize_unsigned(sender.public_key());
        let rumor = SingleThreadPow
            .compute(rumor, std::num::NonZeroU8::new(bits).unwrap())
            .unwrap();
        GiftWrapBuilder::new(collector.public_key(), rumor)
            .finalize(&sender)
            .unwrap()
    }

    fn content(week: &str) -> String {
        format!(
            r#"{{"v":1,"week":"{week}","version":"0.32","platform":"linux","tor":"on",
            "ble":"no","nostr":"yes","direct":"no","peers":"6-20","messages":"1-10",
            "relays_reachable":"76-100","energy":"full"}}"#
        )
    }

    #[test]
    fn counts_a_report_once_and_refuses_weak_work() {
        let collector = Keys::generate();
        let week = iso_week(Utc::now().date_naive());
        let mut state = State::default();
        let ev = wrap(&collector, &content(&week), POW_BITS);
        assert!(take(&collector, &ev, &mut state).unwrap());
        assert!(!take(&collector, &ev, &mut state).unwrap());
        assert_eq!(state.weeks[&week].n, 1);

        let weak = wrap(&collector, &content(&week), 4);
        assert!(take(&collector, &weak, &mut state).is_err());
        let old = wrap(&collector, &content("2020-W01"), POW_BITS);
        assert!(take(&collector, &old, &mut state).is_err());
        let other = Keys::generate();
        let not_for_us = wrap(&other, &content(&week), POW_BITS);
        assert!(take(&collector, &not_for_us, &mut state).is_err());
    }

    #[test]
    fn nothing_leaves_below_the_minimum() {
        let last = iso_week(Utc::now().date_naive() - chrono::Days::new(7));
        let r = Report::parse(&content(&last)).unwrap();
        let mut state = State::default();
        for _ in 0..19 {
            state.weeks.entry(last.clone()).or_default().add(&r);
        }
        assert_eq!(series(&state, 20.0, 0).len(), 1);
        state.weeks.get_mut(&last).unwrap().add(&r);
        let s = series(&state, 20.0, 0);
        let names: Vec<String> = s
            .iter()
            .map(|t| {
                t.labels
                    .iter()
                    .map(|l| format!("{}={}", l.name, l.value))
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .collect();
        let has = |x: &str| names.iter().any(|n| n.contains(x));
        assert!(has("__name__=b2_usage_reports"));
        assert!(has("platform=linux"));
        // No report says "ios": its estimate is 0, under the minimum.
        assert!(!has("platform=ios"));
    }
}
