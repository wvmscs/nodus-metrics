// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The closed list: which metrics and which labels leave the server.
//!
//! 1. A series leaves only if its name is in the list. A name also covers its suffixes
//!    `_total`, `_bucket`, `_sum`, `_count` and `_info`. `_created` never leaves.
//! 2. A label leaves only if the list names it for that metric. `le` and `quantile`
//!    always leave. When a label is removed, the series that become identical are added.
//! 3. A series whose kept label value looks like an address or a key (IPv4, IPv6, e-mail,
//!    `npub1…`, `nsec1…`, 64 hexadecimal digits) does not leave at all.

use std::collections::{BTreeMap, HashMap};

use anyhow::{bail, Context, Result};
use regex::Regex;
use serde::Deserialize;

use crate::expo::Sample;

const SUFFIXES: [&str; 5] = ["_total", "_bucket", "_sum", "_count", "_info"];
const ALWAYS_KEPT: [&str; 2] = ["le", "quantile"];

/// The built-in lists, by name.
pub const BUILT_IN: [(&str, &str); 7] = [
    ("relay", include_str!("../lists/relay.toml")),
    ("blossom", include_str!("../lists/blossom.toml")),
    ("b2", include_str!("../lists/b2.toml")),
    ("host", include_str!("../lists/host.toml")),
    ("jupyterhub", include_str!("../lists/jupyterhub.toml")),
    ("b2-usage", include_str!("../lists/b2-usage.toml")),
    ("geo-lists", include_str!("../lists/geo-lists.toml")),
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListFile {
    #[serde(default)]
    metric: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    #[serde(default)]
    labels: Vec<String>,
}

/// A closed list of metrics.
#[derive(Debug)]
pub struct AllowList {
    /// Base name → labels kept.
    metrics: HashMap<String, Vec<String>>,
    personal: Regex,
}

/// What [`AllowList::apply`] did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Series read.
    pub read: usize,
    /// Series not in the list.
    pub not_listed: usize,
    /// Series refused because a label value looks like an address or a key.
    pub personal: usize,
}

impl AllowList {
    /// Reads a list: the name of a built-in list, or the path of a TOML file.
    pub fn load(spec: &str) -> Result<Self> {
        if let Some((_, text)) = BUILT_IN.iter().find(|(n, _)| *n == spec) {
            return Self::parse(text);
        }
        let text = std::fs::read_to_string(spec)
            .with_context(|| format!("list {spec}: neither a built-in list nor a file"))?;
        Self::parse(&text).with_context(|| format!("list {spec}"))
    }

    /// Reads a list from its TOML text.
    pub fn parse(text: &str) -> Result<Self> {
        let file: ListFile = toml::from_str(text)?;
        let mut metrics = HashMap::new();
        for e in file.metric {
            if e.name.is_empty() || SUFFIXES.iter().any(|s| e.name.ends_with(s)) {
                bail!("metric {:?}: give the name without its suffix", e.name);
            }
            metrics.insert(e.name, e.labels);
        }
        Ok(Self {
            metrics,
            personal: personal_regex(),
        })
    }

    /// Whether a label value looks like an address or a key (rule 3).
    pub fn is_personal(&self, value: &str) -> bool {
        self.personal.is_match(value)
    }

    /// The names of the listed metrics, sorted.
    pub fn names(&self) -> Vec<&str> {
        let mut v: Vec<&str> = self.metrics.keys().map(String::as_str).collect();
        v.sort_unstable();
        v
    }

    fn labels_for(&self, name: &str) -> Option<&Vec<String>> {
        if let Some(l) = self.metrics.get(name) {
            return Some(l);
        }
        SUFFIXES
            .iter()
            .find_map(|s| name.strip_suffix(s).and_then(|b| self.metrics.get(b)))
    }

    /// Keeps what the list allows. The result is sorted and has no duplicate series.
    pub fn apply(&self, samples: Vec<Sample>) -> (Vec<Sample>, Outcome) {
        let mut out = Outcome {
            read: samples.len(),
            ..Outcome::default()
        };
        let mut kept: BTreeMap<(String, Vec<(String, String)>), f64> = BTreeMap::new();
        for s in samples {
            let Some(allowed) = self.labels_for(&s.name) else {
                out.not_listed += 1;
                continue;
            };
            let mut labels: Vec<(String, String)> = s
                .labels
                .into_iter()
                .filter(|(k, _)| {
                    ALWAYS_KEPT.contains(&k.as_str()) || allowed.iter().any(|a| a == k)
                })
                .collect();
            if labels
                .iter()
                .any(|(k, v)| !ALWAYS_KEPT.contains(&k.as_str()) && self.personal.is_match(v))
            {
                out.personal += 1;
                continue;
            }
            labels.sort();
            *kept.entry((s.name, labels)).or_insert(0.0) += s.value;
        }
        let samples = kept
            .into_iter()
            .map(|((name, labels), value)| Sample {
                name,
                labels,
                value,
            })
            .collect();
        (samples, out)
    }
}

/// The relabelling rule of the receiver (YAML, Prometheus syntax): it keeps the series
/// of every built-in list, the `up` series and the agent's own series, and drops all
/// others. A tier that sends with another program cannot add metrics outside the lists.
pub fn receiver_relabel() -> Result<String> {
    let mut names = Vec::new();
    for (n, _) in BUILT_IN {
        names.extend(AllowList::load(n)?.names().into_iter().map(str::to_string));
    }
    names.sort_unstable();
    names.dedup();
    // REUSE-IgnoreStart
    let mut out = String::from(
        "# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)\n\
         # SPDX-License-Identifier: GPL-3.0-or-later\n\
         #\n\
         # Generated by `nodus-metrics-agent relabel`: do not edit by hand.\n\
         # Keeps only the metrics of the built-in lists of the agent.\n\
         - action: keep\n  source_labels: [__name__]\n  regex: \"(",
    );
    // REUSE-IgnoreEnd
    out.push_str(&names.join("|"));
    out.push_str(")(_total|_bucket|_sum|_count|_info)?|up|nodus_metrics_agent_build_info|nodus_metrics_agent_last_send_seconds|nodus_metrics_agent_targets\"\n");
    Ok(out)
}

/// A label value that looks like an address or a key.
fn personal_regex() -> Regex {
    Regex::new(concat!(
        r"(?i)(\b\d{1,3}(\.\d{1,3}){3}\b",             // IPv4
        r"|\b[0-9a-f]{0,4}(:[0-9a-f]{0,4}){2,7}\b",    // IPv6
        r"|[^\s@]+@[^\s@]+",                           // e-mail
        r"|\b(npub|nsec|nprofile|note)1[0-9a-z]{20,}", // Nostr keys (bech32)
        r"|\b[0-9a-f]{64}\b)",                         // hexadecimal key or hash
    ))
    .expect("valid regex")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expo::parse;

    fn list() -> AllowList {
        AllowList::parse(
            "[[metric]]\nname = \"a\"\nlabels = [\"kind\"]\n[[metric]]\nname = \"h\"\n",
        )
        .unwrap()
    }

    #[test]
    fn keeps_only_listed_names_and_suffixes() {
        let (s, _) = parse("a 1\na_total 2\na_created 3\nb 4\nh_bucket{le=\"1\"} 5\nh_sum 6\n");
        let (kept, out) = list().apply(s);
        let names: Vec<_> = kept.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["a", "a_total", "h_bucket", "h_sum"]);
        assert_eq!(out.not_listed, 2);
    }

    #[test]
    fn removes_unlisted_labels_and_adds_merged_series() {
        let (s, _) = parse("a{kind=\"x\",peer=\"p1\"} 1\na{kind=\"x\",peer=\"p2\"} 2\n");
        let (kept, _) = list().apply(s);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].labels, vec![("kind".into(), "x".into())]);
        assert_eq!(kept[0].value, 3.0);
    }

    #[test]
    fn refuses_addresses_and_keys() {
        for v in [
            "192.0.2.7",
            "2001:db8::1",
            "fe80::1",
            "alice@example.org",
            "npub1qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq",
            "ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12ab12",
        ] {
            let (s, _) = parse(&format!("a{{kind=\"{v}\"}} 1\n"));
            let (kept, out) = list().apply(s);
            assert!(kept.is_empty(), "{v} left the server");
            assert_eq!(out.personal, 1);
        }
        let (s, _) = parse("a{kind=\"rate-limited\"} 1\nh_bucket{le=\"0.25\"} 1\n");
        assert_eq!(list().apply(s).0.len(), 2);
    }

    #[test]
    fn built_in_lists_are_valid() {
        for (name, _) in BUILT_IN {
            let l = AllowList::load(name).unwrap();
            assert!(!l.names().is_empty(), "{name}");
        }
    }

    #[test]
    fn receiver_relabel_is_up_to_date() {
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../deploy/private/vmagent/receive-relabel.yml"
        );
        let on_disk = std::fs::read_to_string(file).unwrap_or_default();
        assert_eq!(
            on_disk,
            receiver_relabel().unwrap(),
            "run: cargo run -p nodus-metrics-agent -- relabel > deploy/private/vmagent/receive-relabel.yml"
        );
    }

    #[test]
    fn refuses_a_name_with_its_suffix() {
        assert!(AllowList::parse("[[metric]]\nname = \"a_total\"\n").is_err());
    }
}
