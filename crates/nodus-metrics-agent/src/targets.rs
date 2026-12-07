// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! A file of targets written by another program, in the `file_sd` format of Prometheus:
//! a JSON list of groups, each with `targets` (`host:port`) and `labels`.
//!
//! - Only the labels named in the settings are kept; the others (for example
//!   `__meta_…`) stay on the server.
//! - A target whose kept label looks like an address or a key is not read at all.
//! - The address of a target is used to read it, and never leaves the server.

use std::collections::BTreeMap;

use anyhow::{bail, Result};
use serde::Deserialize;

use crate::filter::AllowList;

#[derive(Deserialize)]
struct Group {
    targets: Vec<String>,
    #[serde(default)]
    labels: BTreeMap<String, String>,
}

/// One target of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// `http://host:port/metrics`.
    pub url: String,
    /// The kept labels, sorted.
    pub labels: Vec<(String, String)>,
}

/// Reads the text of a file of targets. `keep`: the labels that leave. Returns the
/// targets and the number of targets refused by rule 3 of the closed lists.
pub fn parse(text: &str, keep: &[String], list: &AllowList) -> Result<(Vec<Found>, usize)> {
    let groups: Vec<Group> = serde_json::from_str(text)?;
    let mut out = Vec::new();
    let mut refused = 0;
    for g in groups {
        let labels: Vec<(String, String)> = g
            .labels
            .into_iter()
            .filter(|(k, _)| keep.iter().any(|x| x == k))
            .collect();
        for t in g.targets {
            if t.is_empty() || t.contains('/') || t.contains('@') || !t.contains(':') {
                bail!("target {t:?}: give host:port, without scheme or path");
            }
            if labels.iter().any(|(_, v)| list.is_personal(v)) {
                refused += 1;
                continue;
            }
            out.push(Found {
                url: format!("http://{t}/metrics"),
                labels: labels.clone(),
            });
        }
    }
    Ok((out, refused))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> AllowList {
        AllowList::load("b2").unwrap()
    }

    #[test]
    fn keeps_only_the_named_labels() {
        let text = r#"[
          {"targets": ["jupyter-ab12:9464"],
           "labels": {"session": "7f3a09c1d2e4b5a6", "__meta_user": "ab12", "user": "ab12"}},
          {"targets": ["[fd00::5]:9464"], "labels": {"session": "00112233aabbccdd"}}
        ]"#;
        let (found, refused) = parse(text, &["session".into()], &list()).unwrap();
        assert_eq!(refused, 0);
        assert_eq!(
            found,
            vec![
                Found {
                    url: "http://jupyter-ab12:9464/metrics".into(),
                    labels: vec![("session".into(), "7f3a09c1d2e4b5a6".into())],
                },
                Found {
                    url: "http://[fd00::5]:9464/metrics".into(),
                    labels: vec![("session".into(), "00112233aabbccdd".into())],
                },
            ]
        );
    }

    #[test]
    fn refuses_personal_values_and_bad_targets() {
        let text = r#"[{"targets": ["a:1"], "labels": {"session": "10.1.2.3"}}]"#;
        let (found, refused) = parse(text, &["session".into()], &list()).unwrap();
        assert!(found.is_empty());
        assert_eq!(refused, 1);
        for bad in [
            r#"[{"targets": ["http://a:1"]}]"#,
            r#"[{"targets": ["a"]}]"#,
            "{",
        ] {
            assert!(parse(bad, &[], &list()).is_err(), "{bad}");
        }
        assert_eq!(parse("[]", &[], &list()).unwrap().0, vec![]);
    }
}
