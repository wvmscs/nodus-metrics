// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The settings file of the agent (TOML). The token is never in this file: it comes
//! from the environment (`NODUS_METRICS_TOKEN`).

use std::time::Duration;

use anyhow::{bail, Context, Result};
use serde::Deserialize;

use nodus_metrics_agent::filter::AllowList;

/// The settings file.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// The name of this server in the supervision (label `instance`). The operator
    /// chooses it; it is never read from the machine.
    pub instance: String,
    /// Time between two readings.
    #[serde(default = "default_interval", with = "humantime_serde")]
    pub interval: Duration,
    /// How long readings wait when the receiver does not answer. Older ones are dropped.
    #[serde(default = "default_keep", with = "humantime_serde")]
    pub keep: Duration,
    /// Where the readings go.
    pub send: Send,
    /// What the agent reads.
    #[serde(rename = "target")]
    pub targets: Vec<Target>,
}

/// Where the readings go.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Send {
    /// The remote write address of the receiver (`https://…/api/v1/write`).
    pub url: String,
    /// A proxy for the sending only, e.g. `socks5h://[::1]:9050` to send through Tor.
    #[serde(default)]
    pub proxy: Option<String>,
    /// Time limit of one sending.
    #[serde(default = "default_timeout", with = "humantime_serde")]
    pub timeout: Duration,
}

/// One endpoint the agent reads.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    /// The label `job` (`relay`, `blossom`, `b2`…).
    pub job: String,
    /// `http://host:port/metrics`, `https://…`, or `unix:/path/of/socket` (path `/metrics`).
    pub url: String,
    /// The closed list: a built-in list (`relay`, `blossom`, `b2`, `host`, `jupyterhub`,
    /// `b2-usage`)
    /// or the path of a TOML file.
    pub list: String,
}

fn default_interval() -> Duration {
    Duration::from_secs(30)
}
fn default_keep() -> Duration {
    Duration::from_secs(6 * 3600)
}
fn default_timeout() -> Duration {
    Duration::from_secs(20)
}

impl Config {
    /// Reads and checks the settings file. Returns the settings and one list per target.
    pub fn load(path: &str) -> Result<(Self, Vec<AllowList>)> {
        let text = std::fs::read_to_string(path).with_context(|| format!("read {path}"))?;
        let cfg: Config = toml::from_str(&text).with_context(|| format!("read {path}"))?;
        if cfg.instance.trim().is_empty() {
            bail!("instance: give the name of this server");
        }
        if cfg.targets.is_empty() {
            bail!("give at least one [[target]]");
        }
        if cfg.interval < Duration::from_secs(5) {
            bail!("interval: 5 s at least");
        }
        let mut lists = Vec::new();
        for t in &cfg.targets {
            if !(t.url.starts_with("http://")
                || t.url.starts_with("https://")
                || t.url.starts_with("unix:"))
            {
                bail!(
                    "target {}: url starts with http://, https:// or unix:",
                    t.job
                );
            }
            lists.push(AllowList::load(&t.list)?);
        }
        Ok((cfg, lists))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_example() {
        let dir = std::env::temp_dir().join("nm-agent-config-test.toml");
        std::fs::write(&dir, include_str!("../agent.example.toml")).unwrap();
        let (cfg, lists) = Config::load(dir.to_str().unwrap()).unwrap();
        assert_eq!(cfg.targets.len(), lists.len());
        assert_eq!(cfg.interval, Duration::from_secs(30));
    }
}
