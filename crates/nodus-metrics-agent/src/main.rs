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

use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use tracing::{info, warn};

use nodus_metrics_agent::expo;
use nodus_metrics_agent::filter::{self, AllowList};
use nodus_metrics_agent::remote::{self, TimeSeries};

use crate::config::Config;

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Series in one sending at most.
const MAX_SERIES_PER_SEND: usize = 20_000;

#[derive(Parser)]
#[command(name = "nodus-metrics-agent", version, about)]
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
            let mut answered = vec![true; cfg.targets.len()];
            let batch = read_all(&cfg, &lists, &scraper, true, &mut answered).await;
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

/// Reads every target once, applies its list, and adds `job`, `instance` and `up`.
async fn read_all(
    cfg: &Config,
    lists: &[AllowList],
    client: &reqwest::Client,
    verbose: bool,
    answered: &mut [bool],
) -> Vec<TimeSeries> {
    let ts = now_ms();
    let timeout = cfg.interval.min(Duration::from_secs(10));
    let reads = cfg.targets.iter().map(|t| {
        let client = client.clone();
        let url = t.url.clone();
        async move { fetch::fetch(&client, &url, timeout).await }
    });
    let texts = futures_join(reads).await;
    let mut out = Vec::new();
    for (i, ((t, list), text)) in cfg.targets.iter().zip(lists).zip(texts).enumerate() {
        let base = [
            ("instance".to_string(), cfg.instance.clone()),
            ("job".to_string(), t.job.clone()),
        ];
        let up = match text {
            Ok(text) => {
                let (samples, bad) = expo::parse(&text);
                let (kept, outcome) = list.apply(samples);
                if verbose {
                    eprintln!(
                        "{}: {} series read, {} kept, {} not in the list, {} refused \
                         (address or key), {} lines not read",
                        t.job,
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
                if !verbose && !answered[i] {
                    info!(job = %t.job, "read");
                }
                answered[i] = true;
                1.0
            }
            Err(e) => {
                if verbose {
                    eprintln!("{}: not read: {e:#}", t.job);
                } else if answered[i] {
                    warn!(job = %t.job, "not read: {e:#}");
                }
                answered[i] = false;
                0.0
            }
        };
        out.push(remote::series("up", &base, up, ts));
    }
    out.push(remote::series(
        "nodus_metrics_agent_build_info",
        &[
            ("instance".into(), cfg.instance.clone()),
            ("version".into(), VERSION.into()),
        ],
        1.0,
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
    if token.is_empty() {
        warn!("NODUS_METRICS_TOKEN is empty: the receiver will probably refuse");
    }
    let scraper = scrape_client()?;
    let mut sender = send_client(&cfg)?;
    let mut waiting: VecDeque<(Instant, Vec<TimeSeries>)> = VecDeque::new();
    let mut tick = tokio::time::interval(cfg.interval);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut failing = false;
    // A target is said "not read" once, then again only after it answered.
    let mut answered = vec![true; cfg.targets.len()];
    info!(
        instance = %cfg.instance,
        targets = cfg.targets.len(),
        "nodus-metrics-agent {VERSION} started"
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
                    answered = vec![true; c.targets.len()];
                    (sender, cfg, lists) = (s, c, l);
                    info!(instance = %cfg.instance, targets = cfg.targets.len(), "settings applied");
                }
                Err(e) => warn!("settings file refused, the previous settings stay: {e:#}"),
            }
        }
        let batch = read_all(&cfg, &lists, &scraper, false, &mut answered).await;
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
    if !token.is_empty() {
        req = req.bearer_auth(token);
    }
    let resp = req.send().await?;
    let status = resp.status();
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
