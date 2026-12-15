// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! `nodus-metrics-opendata`: writes the open data of NodusRetis once a day.
//!
//! For each dataset of `datasets.toml`, and for each finished day (UTC):
//! - `<dataset>/<YYYY>/<YYYY-MM-DD>.csv`: one row per hour;
//! - `<dataset>/daily.csv`: one row per day (mean of the hours);
//! - on the first day of a month, `<dataset>/archives/<YYYY-MM>.tar.gz`: the hourly files
//!   of the month before.
//!
//! `datapackage.json` (Frictionless Data) describes every file, with its licence.
//! A column that has a `count_query` is written only when the count reaches
//! `min_contributions` (otherwise the cell stays empty). Days already written are not
//! written again; missing days are written on start (30 days back at most, never before
//! the first start, kept in `.since`).

mod data;

use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result};
use chrono::{NaiveDate, NaiveTime, Utc};
use clap::{Parser, Subcommand};
use tracing::{info, warn};

use crate::data::Config;

#[derive(Parser)]
#[command(name = "nodus-metrics-opendata", version = env!("NM_VERSION_TEXT"), about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Writes the missing days, then each new day at the time of the settings.
    Run(Args),
    /// Writes one day, and exits.
    Day {
        #[command(flatten)]
        args: Args,
        /// The day (UTC), YYYY-MM-DD.
        day: NaiveDate,
    },
}

#[derive(clap::Args)]
struct Args {
    /// The settings file.
    #[arg(
        short,
        long,
        env = "NM_OPENDATA_CONFIG",
        default_value = "datasets.toml"
    )]
    config: PathBuf,
    /// The address of the public storage (Prometheus query API).
    #[arg(
        long,
        env = "NM_OPENDATA_SOURCE",
        default_value = "http://victoriametrics:8428"
    )]
    source: String,
    /// The folder of the files.
    #[arg(long, env = "NM_OPENDATA_OUT", default_value = "/srv")]
    out: PathBuf,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env("NM_OPENDATA_LOG")
                .unwrap_or_else(|_| "info".into()),
        )
        .with_target(false)
        .init();
    match Cli::parse().command {
        Command::Day { args, day } => {
            let cfg = Config::load(&args.config)?;
            let w = data::Writer::new(&cfg, &args.source, &args.out)?;
            w.write_day(day).await?;
            w.write_package()
        }
        Command::Run(args) => run(args).await,
    }
}

async fn run(args: Args) -> Result<()> {
    Config::load(&args.config)?;
    let since = data::since(&args.out)?;
    info!(%since, "nodus-metrics-opendata started");
    loop {
        // The settings are read again before each writing: a change needs no restart.
        let cfg = Config::load(&args.config)?;
        let at = NaiveTime::parse_from_str(&cfg.at, "%H:%M").context("at: HH:MM")?;
        let w = data::Writer::new(&cfg, &args.source, &args.out)?;
        let today = Utc::now().date_naive();
        for back in (1..=30).rev() {
            let day = today - chrono::Days::new(back);
            if day < since || w.is_written(day) {
                continue;
            }
            match w.write_day(day).await {
                Ok(()) => info!(%day, "written"),
                Err(e) => warn!(%day, "not written: {e:#}"),
            }
        }
        w.write_package()?;
        let next = (today + chrono::Days::new(1)).and_time(at).and_utc();
        let wait = (next - Utc::now())
            .to_std()
            .unwrap_or(Duration::from_secs(60));
        tokio::select! {
            _ = tokio::time::sleep(wait) => {}
            _ = tokio::signal::ctrl_c() => return Ok(()),
        }
    }
}
