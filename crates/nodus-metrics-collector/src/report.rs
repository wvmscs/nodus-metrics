// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The voluntary report of a B2 node, version 1 (`docs/usage-report.md`).
//!
//! Every field has a closed set of values. Before sending, the node replaces each noisy
//! field, with the probability [`NOISE`], by a value drawn at random among all the values
//! of that field (randomised response). The collector corrects the totals with
//! [`estimate`]. One report alone proves nothing about its sender.

use std::collections::BTreeMap;

use anyhow::{bail, Result};
use serde::Deserialize;

/// Kind of the rumor (the inner event of the NIP-59 gift wrap).
pub const RUMOR_KIND: u16 = 9420;
/// Proof of work of the rumor (NIP-13), in leading zero bits.
pub const POW_BITS: u8 = 20;
/// Probability that a noisy field carries a random value.
pub const NOISE: f64 = 0.25;

/// The fields with noise, and their values.
pub const FIELDS: [(&str, &[&str]); 9] = [
    (
        "platform",
        &[
            "ios", "android", "macos", "linux", "windows", "web", "other",
        ],
    ),
    ("tor", &["on", "off"]),
    ("ble", &["yes", "no"]),
    ("nostr", &["yes", "no"]),
    ("direct", &["yes", "no"]),
    ("peers", &["0", "1-5", "6-20", "21+"]),
    ("messages", &["0", "1-10", "11-100", "101+"]),
    ("relays_reachable", &["0-25", "26-50", "51-75", "76-100"]),
    ("energy", &["full", "eco", "auto"]),
];

/// The content of the rumor (JSON).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    /// Version of the format: 1.
    pub v: u8,
    /// The ISO week the report describes: `2026-W49`.
    pub week: String,
    /// Version of B2, `major.minor` (no noise).
    pub version: String,
    pub platform: String,
    pub tor: String,
    pub ble: String,
    pub nostr: String,
    pub direct: String,
    pub peers: String,
    pub messages: String,
    pub relays_reachable: String,
    pub energy: String,
}

impl Report {
    /// Reads and checks a report. Every value must be in its closed set.
    pub fn parse(content: &str) -> Result<Self> {
        let r: Report = serde_json::from_str(content)?;
        if r.v != 1 {
            bail!("version {} of the format", r.v);
        }
        let ok_version = r.version.split_once('.').is_some_and(|(a, b)| {
            !a.is_empty()
                && !b.is_empty()
                && a.len() <= 3
                && b.len() <= 3
                && a.chars().chain(b.chars()).all(|c| c.is_ascii_digit())
        });
        if !ok_version {
            bail!("version {:?}", r.version);
        }
        for (name, value) in r.fields() {
            let allowed = FIELDS
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| *v)
                .unwrap_or(&[]);
            if !allowed.contains(&value) {
                bail!("{name}: {value:?} is not an allowed value");
            }
        }
        Ok(r)
    }

    /// The noisy fields, in the order of [`FIELDS`].
    pub fn fields(&self) -> [(&'static str, &str); 9] {
        [
            ("platform", &self.platform),
            ("tor", &self.tor),
            ("ble", &self.ble),
            ("nostr", &self.nostr),
            ("direct", &self.direct),
            ("peers", &self.peers),
            ("messages", &self.messages),
            ("relays_reachable", &self.relays_reachable),
            ("energy", &self.energy),
        ]
    }
}

/// Corrects the noise: the estimated number of reports whose true value is `value`,
/// from `observed` reports with that value among `n`, for a field with `k` values.
pub fn estimate(observed: u64, n: u64, k: usize) -> f64 {
    let e = (observed as f64 - n as f64 * NOISE / k as f64) / (1.0 - NOISE);
    e.clamp(0.0, n as f64)
}

/// The totals of one week: number of reports, and count per `field=value`.
#[derive(Debug, Default, Clone, serde::Serialize, Deserialize, PartialEq)]
pub struct Week {
    pub n: u64,
    pub counts: BTreeMap<String, u64>,
}

impl Week {
    /// Adds one report. The report itself is not kept.
    pub fn add(&mut self, r: &Report) {
        self.n += 1;
        for (f, v) in r.fields() {
            *self.counts.entry(format!("{f}={v}")).or_default() += 1;
        }
        *self
            .counts
            .entry(format!("version={}", r.version))
            .or_default() += 1;
    }

    /// The estimated count of `field=value` (noise corrected; `version` has no noise).
    pub fn estimated(&self, field: &str, value: &str) -> f64 {
        let observed = self
            .counts
            .get(&format!("{field}={value}"))
            .copied()
            .unwrap_or(0);
        match FIELDS.iter().find(|(n, _)| *n == field) {
            Some((_, values)) => estimate(observed, self.n, values.len()),
            None => observed as f64,
        }
    }

    /// The versions seen.
    pub fn versions(&self) -> Vec<&str> {
        self.counts
            .keys()
            .filter_map(|k| k.strip_prefix("version="))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"{"v":1,"week":"2026-W49","version":"0.32","platform":"ios",
        "tor":"on","ble":"yes","nostr":"yes","direct":"no","peers":"1-5","messages":"11-100",
        "relays_reachable":"76-100","energy":"auto"}"#;

    #[test]
    fn reads_a_good_report() {
        let r = Report::parse(GOOD).unwrap();
        assert_eq!(r.platform, "ios");
    }

    #[test]
    fn refuses_unknown_fields_and_values() {
        assert!(Report::parse(&GOOD.replace("\"ios\"", "\"amiga\"")).is_err());
        assert!(Report::parse(&GOOD.replace("\"0.32\"", "\"0.32.1-abc\"")).is_err());
        assert!(Report::parse(&GOOD.replace("\"v\":1,", "\"v\":1,\"nick\":\"bob\",")).is_err());
    }

    #[test]
    fn the_estimate_removes_the_noise() {
        // 1000 nodes, 400 with Tor on. With noise 0.25 on 2 values, the expected observed
        // count is 400 * 0.75 + 1000 * 0.25 / 2 = 425.
        assert!((estimate(425, 1000, 2) - 400.0).abs() < 1e-9);
        assert_eq!(estimate(0, 10, 2), 0.0);
    }

    #[test]
    fn week_totals() {
        let mut w = Week::default();
        let r = Report::parse(GOOD).unwrap();
        for _ in 0..40 {
            w.add(&r);
        }
        assert_eq!(w.n, 40);
        assert_eq!(w.versions(), vec!["0.32"]);
        assert!(w.estimated("tor", "on") > 39.0);
        assert_eq!(w.estimated("version", "0.32"), 40.0);
    }
}
