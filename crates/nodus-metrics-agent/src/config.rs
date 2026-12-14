// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The settings file of the agent (TOML). The token is never in this file: it comes
//! from the environment (`NODUS_METRICS_TOKEN`).

use std::time::Duration;

use anyhow::{bail, Context, Result};
use serde::Deserialize;

use nodus_metrics_agent::filter::AllowList;
use nodus_metrics_agent::targets;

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
    #[serde(default, rename = "target")]
    pub targets: Vec<Target>,
    /// Files of targets that another program writes (format `file_sd` of Prometheus).
    #[serde(default, rename = "target_file")]
    pub target_files: Vec<TargetFile>,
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
    /// `http://host:port/metrics`, `https://…`, `unix:/path/of/socket` (path `/metrics`), or
    /// `file:/absolute/path` (a file in the text format that another program writes).
    pub url: String,
    /// The closed list: a built-in list (`relay`, `blossom`, `b2`, `host`, `jupyterhub`,
    /// `b2-usage`, `geo-lists`)
    /// or the path of a TOML file.
    pub list: String,
    /// The name of an environment variable that holds a token for reading this target
    /// (`Authorization: Bearer`). The token itself is never in this file.
    #[serde(default)]
    pub token_env: Option<String>,
    /// The token, read from `token_env` when the settings are loaded.
    #[serde(skip)]
    pub token: Option<String>,
}

/// A file of targets that another program writes and changes, for example the hub of the
/// demonstration, which adds each instance before it starts and removes it after it stops.
/// Format `file_sd` of Prometheus: a JSON list of `{"targets": ["host:port"], "labels":
/// {…}}`. Each target is read at `http://host:port/metrics`. The address never leaves the
/// server.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetFile {
    /// The label `job` of these targets.
    pub job: String,
    /// The path of the file. A missing file means no target.
    pub path: String,
    /// The closed list of these targets (as for `[[target]]`).
    pub list: String,
    /// The labels of the file that leave with the series (for example `session`). Any
    /// other label of the file stays on the server.
    #[serde(default)]
    pub labels: Vec<String>,
    /// As for `[[target]]`.
    #[serde(default)]
    pub token_env: Option<String>,
    /// As for `[[target]]`.
    #[serde(skip)]
    pub token: Option<String>,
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

/// Reads the token named by `token_env`. A named variable that is empty or absent is an
/// error: the agent does not start without the token it was told to use.
fn token(job: &str, token_env: &Option<String>) -> Result<Option<String>> {
    let Some(var) = token_env else {
        return Ok(None);
    };
    match std::env::var(var) {
        Ok(t) if !t.trim().is_empty() => Ok(Some(t.trim().to_string())),
        _ => bail!("target {job}: the environment variable {var} (token_env) is empty"),
    }
}

/// A label name that may come from a file of targets.
fn check_label(job: &str, name: &str) -> Result<()> {
    let valid = name
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !valid || name.starts_with("__") || ["instance", "job"].contains(&name) {
        bail!("target_file {job}: label {name:?} cannot leave (reserved or not a label name)");
    }
    Ok(())
}

impl Config {
    /// Reads and checks the settings file. Returns the settings and one list per target,
    /// the `[[target]]` first, then the `[[target_file]]`.
    pub fn load(path: &str) -> Result<(Self, Vec<AllowList>)> {
        let text = std::fs::read_to_string(path).with_context(|| format!("read {path}"))?;
        let mut cfg: Config = toml::from_str(&text).with_context(|| format!("read {path}"))?;
        if cfg.instance.trim().is_empty() {
            bail!("instance: give the name of this server");
        }
        if cfg.targets.is_empty() && cfg.target_files.is_empty() {
            bail!("give at least one [[target]] or [[target_file]]");
        }
        if cfg.interval < Duration::from_secs(5) {
            bail!("interval: 5 s at least");
        }
        let mut lists = Vec::new();
        for t in &mut cfg.targets {
            if !(t.url.starts_with("http://")
                || t.url.starts_with("https://")
                || t.url.starts_with("unix:")
                || t.url.starts_with("file:"))
            {
                bail!(
                    "target {}: url starts with http://, https://, unix: or file:",
                    t.job
                );
            }
            if let Some(path) = t.url.strip_prefix("file:") {
                // The agent does not guess a folder: « ~ » and relative paths are refused.
                if !path.starts_with('/') {
                    bail!(
                        "target {}: file: takes an absolute path, as file:/home/…",
                        t.job
                    );
                }
                if t.token_env.is_some() {
                    bail!("target {}: a file: target takes no token_env", t.job);
                }
            }
            t.token = token(&t.job, &t.token_env)?;
            lists.push(AllowList::load(&t.list)?);
        }
        for f in &mut cfg.target_files {
            for l in &f.labels {
                check_label(&f.job, l)?;
            }
            f.token = token(&f.job, &f.token_env)?;
            let list = AllowList::load(&f.list)?;
            // A file that exists must be readable now; a missing one means no target yet.
            match std::fs::read_to_string(&f.path) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => bail!("target_file {}: {}: {e}", f.job, f.path),
                Ok(text) => {
                    targets::parse(&text, &f.labels, &list)
                        .with_context(|| format!("target_file {}: {}", f.job, f.path))?;
                }
            }
            lists.push(list);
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

    fn load_text(name: &str, text: &str) -> Result<(Config, Vec<AllowList>)> {
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, text).unwrap();
        Config::load(path.to_str().unwrap())
    }

    const HEAD: &str =
        "instance = \"demo\"\n[send]\nurl = \"https://m.example.org/api/v1/write\"\n";

    #[test]
    fn file_targets_take_an_absolute_path_and_no_token() {
        let target = |url: &str, extra: &str| {
            format!("{HEAD}[[target]]\njob = \"geo-lists\"\nurl = \"{url}\"\nlist = \"geo-lists\"\n{extra}")
        };
        assert!(load_text("nm-file-ok.toml", &target("file:/home/geolist/x.prom", "")).is_ok());
        for (name, url) in [
            ("nm-file-tilde.toml", "file:~/x.prom"),
            ("nm-file-rel.toml", "file:x.prom"),
        ] {
            let e = load_text(name, &target(url, "")).unwrap_err().to_string();
            assert!(e.contains("absolute path"), "{e}");
        }
        let e = load_text(
            "nm-file-token.toml",
            &target("file:/x.prom", "token_env = \"HOME\"\n"),
        )
        .unwrap_err()
        .to_string();
        assert!(e.contains("no token_env"), "{e}");
    }

    #[test]
    fn refuses_an_empty_token() {
        let text = format!(
            "{HEAD}[[target]]\njob = \"hub\"\nurl = \"http://hub:8081/hub/metrics\"\n\
             list = \"jupyterhub\"\ntoken_env = \"NM_TEST_TOKEN_NEVER_SET\"\n"
        );
        let e = load_text("nm-agent-token.toml", &text).unwrap_err();
        assert!(
            format!("{e:#}").contains("NM_TEST_TOKEN_NEVER_SET"),
            "{e:#}"
        );
    }

    #[test]
    fn refuses_reserved_labels_and_a_broken_file() {
        let text = format!(
            "{HEAD}[[target_file]]\njob = \"demo-instance\"\npath = \"/nonexistent/x.json\"\n\
             list = \"b2\"\nlabels = [\"instance\"]\n"
        );
        assert!(load_text("nm-agent-reserved.toml", &text).is_err());
        let file = std::env::temp_dir().join("nm-agent-broken.json");
        std::fs::write(&file, "[{\"targets\": ").unwrap();
        let text = format!(
            "{HEAD}[[target_file]]\njob = \"demo-instance\"\npath = {:?}\nlist = \"b2\"\n",
            file.to_str().unwrap()
        );
        let e = load_text("nm-agent-broken.toml", &text).unwrap_err();
        assert!(format!("{e:#}").contains("target_file"), "{e:#}");
        // A path that cannot be read (here a folder) stops the agent too.
        let text = format!(
            "{HEAD}[[target_file]]\njob = \"demo-instance\"\npath = {:?}\nlist = \"b2\"\n",
            std::env::temp_dir().to_str().unwrap()
        );
        let e = load_text("nm-agent-folder.toml", &text).unwrap_err();
        assert!(format!("{e:#}").contains("target_file"), "{e:#}");
        // A missing file is no target yet: the agent starts.
        let text = format!(
            "{HEAD}[[target_file]]\njob = \"demo-instance\"\npath = \"/nonexistent/x.json\"\n\
             list = \"b2\"\nlabels = [\"session\"]\n"
        );
        let (cfg, lists) = load_text("nm-agent-missing.toml", &text).unwrap();
        assert_eq!((cfg.target_files.len(), lists.len()), (1, 1));
    }
}
