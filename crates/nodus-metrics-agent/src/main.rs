// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! `nodus-metrics-agent`: reads the local `/metrics` endpoints of a server, keeps only a
//! closed list of metrics, and sends them to the NodusRetis supervision with the
//! Prometheus remote write protocol.
//!
//! - It opens no listening port.
//! - The operator sees exactly what leaves: `nodus-metrics-agent show`.
//! - The token comes from the environment only (`NODUS_METRICS_TOKEN`).
//! - The server does not depend on the agent, and the agent does not depend on the
//!   receiver: unsent readings wait (`keep`), then are dropped.

mod config;
mod fetch;

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use tracing::{info, warn};

use nodus_metrics_agent::expo;
use nodus_metrics_agent::filter::{self, AllowList};
use nodus_metrics_agent::remote::{self, TimeSeries};
use nodus_metrics_agent::targets;

use crate::config::Config;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const COMMIT: &str = env!("NM_COMMIT");
/// Series in one sending at most.
const MAX_SERIES_PER_SEND: usize = 20_000;

#[derive(Parser)]
#[command(name = "nodus-metrics-agent", version = env!("NM_VERSION_TEXT"), about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Reads and sends, without end.
    Run {
        /// The settings file.
        #[arg(
            short,
            long,
            env = "NODUS_METRICS_CONFIG",
            default_value = "agent.toml"
        )]
        config: String,
    },
    /// Reads once and prints exactly what would be sent. Sends nothing.
    Show {
        /// The settings file.
        #[arg(
            short,
            long,
            env = "NODUS_METRICS_CONFIG",
            default_value = "agent.toml"
        )]
        config: String,
    },
    /// Prints a built-in list, or the names of the built-in lists.
    Lists {
        /// The list to print.
        name: Option<String>,
    },
    /// Prints the relabelling rule of the receiver: it keeps only the metrics of the
    /// built-in lists (vmagent `-remoteWrite.urlRelabelConfig`).
    Relabel,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env("NODUS_METRICS_LOG")
                .unwrap_or_else(|_| "info".into()),
        )
        .with_target(false)
        .init();
    match Cli::parse().command {
        Command::Lists { name: None } => {
            for (n, _) in filter::BUILT_IN {
                println!("{n}");
            }
            Ok(())
        }
        Command::Lists { name: Some(n) } => match filter::BUILT_IN.iter().find(|(k, _)| *k == n) {
            Some((_, text)) => {
                print!("{text}");
                Ok(())
            }
            None => bail!("no built-in list {n}"),
        },
        Command::Relabel => {
            print!("{}", filter::receiver_relabel()?);
            Ok(())
        }
        Command::Show { config } => {
            let (cfg, lists) = Config::load(&config)?;
            let scraper = scrape_client()?;
            let mut state = State::default();
            let reads = resolve(&cfg, &lists, &mut state, true);
            let batch = read_all(&cfg, &lists, &reads, &scraper, true, &mut state).await;
            for s in &batch {
                println!("{}", text_line(s));
            }
            Ok(())
        }
        Command::Run { config } => run(config).await,
    }
}

fn scrape_client() -> Result<reqwest::Client> {
    // Targets are local: never through a proxy of the environment.
    Ok(reqwest::Client::builder().no_proxy().build()?)
}

fn send_client(cfg: &Config) -> Result<reqwest::Client> {
    let mut b = reqwest::Client::builder()
        .no_proxy()
        .user_agent(concat!("nodus-metrics-agent/", env!("CARGO_PKG_VERSION")));
    if let Some(p) = cfg.send.proxy.as_deref().filter(|p| !p.is_empty()) {
        b = b.proxy(reqwest::Proxy::all(p).context("send.proxy")?);
    }
    Ok(b.build()?)
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// One endpoint to read in this round.
struct Read {
    /// `[[target]]` <n> or `[[target_file]]` <n> + address: the key of `answered`.
    key: String,
    job: String,
    url: String,
    /// Index in the lists: the `[[target]]` first, then the `[[target_file]]`.
    list: usize,
    /// Labels of the file of targets that leave (e.g. `session`).
    labels: Vec<(String, String)>,
    token: Option<String>,
    /// A target of a file: it may not be up yet, or already gone. Not logged, and its
    /// `up` is sent only when it answered.
    from_file: bool,
}

/// What the agent remembers from one round to the next.
#[derive(Default)]
struct State {
    /// A target is said "not read" once, then again only after it answered.
    answered: HashMap<String, bool>,
    /// The last good content of each file of targets, by path, and whether its last
    /// change was refused.
    files: HashMap<String, (Vec<targets::Found>, bool)>,
    /// Time of the last successful sending (seconds since 1970), 0 before the first one.
    last_send: f64,
}

/// The endpoints to read now: the `[[target]]`, and the content of each file of targets.
/// A file that cannot be read keeps its last good content (said once); a missing file
/// means no target.
fn resolve(cfg: &Config, lists: &[AllowList], state: &mut State, verbose: bool) -> Vec<Read> {
    let mut out: Vec<Read> = cfg
        .targets
        .iter()
        .enumerate()
        .map(|(i, t)| Read {
            key: format!("target {i}"),
            job: t.job.clone(),
            url: t.url.clone(),
            list: i,
            labels: Vec::new(),
            token: t.token.clone(),
            from_file: false,
        })
        .collect();
    for (j, f) in cfg.target_files.iter().enumerate() {
        let list = cfg.targets.len() + j;
        let found = match std::fs::read_to_string(&f.path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok((Vec::new(), 0)),
            Err(e) => Err(anyhow::Error::from(e)),
            Ok(text) => targets::parse(&text, &f.labels, &lists[list]),
        };
        let entry = state.files.entry(f.path.clone()).or_default();
        match found {
            Ok((found, refused)) => {
                if verbose && refused > 0 {
                    eprintln!("{}: {refused} targets refused (address or key)", f.job);
                }
                *entry = (found, false);
            }
            Err(e) => {
                if verbose {
                    eprintln!("{}: {} not read: {e:#}", f.job, f.path);
                } else if !entry.1 {
                    warn!(job = %f.job, path = %f.path, "file of targets refused, the previous one stays: {e:#}");
                }
                entry.1 = true;
            }
        }
        for t in &entry.0 {
            out.push(Read {
                key: format!("file {j} {}", t.url),
                job: f.job.clone(),
                url: t.url.clone(),
                list,
                labels: t.labels.clone(),
                token: f.token.clone(),
                from_file: true,
            });
        }
    }
    out
}

/// Reads every target once, applies its list, and adds `job`, `instance` and `up`, then
/// the agent's own series.
async fn read_all(
    cfg: &Config,
    lists: &[AllowList],
    reads: &[Read],
    client: &reqwest::Client,
    verbose: bool,
    state: &mut State,
) -> Vec<TimeSeries> {
    let ts = now_ms();
    let timeout = cfg.interval.min(Duration::from_secs(10));
    let texts = futures_join(reads.iter().map(|r| {
        let client = client.clone();
        let (url, token) = (r.url.clone(), r.token.clone());
        async move { fetch::fetch(&client, &url, token.as_deref(), timeout).await }
    }))
    .await;
    let mut out = Vec::new();
    let mut answered = HashMap::new();
    for (r, text) in reads.iter().zip(texts) {
        let was = state.answered.get(&r.key).copied().unwrap_or(true);
        let mut base = vec![
            ("instance".to_string(), cfg.instance.clone()),
            ("job".to_string(), r.job.clone()),
        ];
        base.extend(r.labels.iter().cloned());
        match text {
            Ok(text) => {
                let (samples, bad) = expo::parse(&text);
                let (kept, outcome) = lists[r.list].apply(samples);
                if verbose {
                    eprintln!(
                        "{}: {} series read, {} kept, {} not in the list, {} refused \
                         (address or key), {} lines not read",
                        r.job,
                        outcome.read,
                        kept.len(),
                        outcome.not_listed,
                        outcome.personal,
                        bad
                    );
                }
                for s in kept {
                    let mut labels = s.labels;
                    labels.extend(base.iter().cloned());
                    out.push(remote::series(&s.name, &labels, s.value, ts));
                }
                if !verbose && !was && !r.from_file {
                    info!(job = %r.job, "read");
                }
                answered.insert(r.key.clone(), true);
                out.push(remote::series("up", &base, 1.0, ts));
            }
            Err(e) => {
                if verbose {
                    eprintln!("{}: not read: {e:#}", r.job);
                } else if was && !r.from_file {
                    warn!(job = %r.job, "not read: {e:#}");
                }
                answered.insert(r.key.clone(), false);
                if !r.from_file {
                    out.push(remote::series("up", &base, 0.0, ts));
                }
            }
        }
    }
    // Targets that are gone are forgotten.
    state.answered = answered;
    let me = [("instance".to_string(), cfg.instance.clone())];
    out.push(remote::series(
        "nodus_metrics_agent_build_info",
        &[
            me[0].clone(),
            ("version".into(), VERSION.into()),
            ("commit".into(), COMMIT.into()),
        ],
        1.0,
        ts,
    ));
    out.push(remote::series(
        "nodus_metrics_agent_targets",
        &me,
        reads.len() as f64,
        ts,
    ));
    out.push(remote::series(
        "nodus_metrics_agent_last_send_seconds",
        &me,
        state.last_send,
        ts,
    ));
    out
}

/// Runs the reads at the same time.
async fn futures_join<F, T>(futs: impl Iterator<Item = F>) -> Vec<T>
where
    F: std::future::Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    let handles: Vec<_> = futs.map(tokio::spawn).collect();
    let mut out = Vec::with_capacity(handles.len());
    for h in handles {
        out.push(h.await.expect("a read never panics"));
    }
    out
}

/// The time of the last change of the settings file.
fn modified(path: &str) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

async fn run(path: String) -> Result<()> {
    let (mut cfg, mut lists) = Config::load(&path)?;
    let mut stamp = modified(&path);
    let token = std::env::var("NODUS_METRICS_TOKEN").unwrap_or_default();
    if token.trim().is_empty() {
        bail!("NODUS_METRICS_TOKEN is empty: give the token of this server (see the guide)");
    }
    let token = token.trim().to_string();
    let scraper = scrape_client()?;
    let mut sender = send_client(&cfg)?;
    let mut waiting: VecDeque<(Instant, Vec<TimeSeries>)> = VecDeque::new();
    let mut tick = tokio::time::interval(cfg.interval);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut failing = false;
    let mut state = State::default();
    info!(
        instance = %cfg.instance,
        targets = cfg.targets.len(),
        target_files = cfg.target_files.len(),
        "nodus-metrics-agent {VERSION} {COMMIT} started"
    );
    loop {
        tokio::select! {
            _ = tick.tick() => {}
            _ = tokio::signal::ctrl_c() => {
                info!("stopped");
                return Ok(());
            }
        }
        // A change of the settings file applies at once, without a restart. A wrong file
        // is refused: the agent keeps the settings it has.
        if modified(&path) != stamp {
            stamp = modified(&path);
            match Config::load(&path).and_then(|(c, l)| Ok((send_client(&c)?, c, l))) {
                Ok((s, c, l)) => {
                    if c.interval != cfg.interval {
                        tick = tokio::time::interval(c.interval);
                        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                        tick.tick().await;
                    }
                    state.files.clear();
                    (sender, cfg, lists) = (s, c, l);
                    info!(instance = %cfg.instance, targets = cfg.targets.len(), "settings applied");
                }
                Err(e) => warn!("settings file refused, the previous settings stay: {e:#}"),
            }
        }
        let reads = resolve(&cfg, &lists, &mut state, false);
        let batch = read_all(&cfg, &lists, &reads, &scraper, false, &mut state).await;
        waiting.push_back((Instant::now(), batch));
        while waiting
            .front()
            .is_some_and(|(at, _)| at.elapsed() > cfg.keep)
        {
            waiting.pop_front();
        }
        while !waiting.is_empty() {
            let mut series = Vec::new();
            let mut taken = 0;
            for (_, b) in waiting.iter() {
                if !series.is_empty() && series.len() + b.len() > MAX_SERIES_PER_SEND {
                    break;
                }
                series.extend(b.iter().cloned());
                taken += 1;
            }
            match send(&sender, &cfg, &token, series).await {
                Ok(()) => {
                    waiting.drain(..taken);
                    state.last_send = now_ms() as f64 / 1000.0;
                    if failing {
                        info!("receiver answers again");
                        failing = false;
                    }
                }
                Err(e) => {
                    if !failing {
                        warn!(
                            "sending failed, readings wait (up to {}): {e:#}",
                            humantime::format_duration(cfg.keep)
                        );
                        failing = true;
                    }
                    break;
                }
            }
        }
    }
}

async fn send(
    client: &reqwest::Client,
    cfg: &Config,
    token: &str,
    series: Vec<TimeSeries>,
) -> Result<()> {
    let mut req = client
        .post(&cfg.send.url)
        .timeout(cfg.send.timeout)
        .header("Content-Type", "application/x-protobuf")
        .header("Content-Encoding", "snappy")
        .header("X-Prometheus-Remote-Write-Version", "0.1.0")
        .body(remote::encode(series));
    req = req.bearer_auth(token);
    let resp = req.send().await?;
    let status = resp.status();
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        bail!("HTTP {status}: the receiver refuses the token NODUS_METRICS_TOKEN");
    }
    if !status.is_success() {
        bail!("HTTP {status}");
    }
    Ok(())
}

/// One series in the text format, for `show`.
fn text_line(s: &TimeSeries) -> String {
    let mut name = "";
    let mut labels = Vec::new();
    for l in &s.labels {
        if l.name == "__name__" {
            name = &l.value;
        } else {
            labels.push(format!(
                "{}=\"{}\"",
                l.name,
                l.value.replace('\\', "\\\\").replace('"', "\\\"")
            ));
        }
    }
    let v = s.samples.first().map(|x| x.value).unwrap_or(f64::NAN);
    format!("{name}{{{}}} {v}", labels.join(","))
}
