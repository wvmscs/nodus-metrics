// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! Reads the text exposition format (Prometheus 0.0.4 and OpenMetrics 1.0).
//!
//! Only the sample lines are kept: `name{label="value",…} value [timestamp]`.
//! Comment lines (`# HELP`, `# TYPE`, `# UNIT`, `# EOF`) are skipped. An exemplar
//! (` # {…} …` after the value) is skipped too.

/// One sample of one series.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    /// The series name, with its suffix (`_total`, `_bucket`…).
    pub name: String,
    /// The labels, in the order of the line.
    pub labels: Vec<(String, String)>,
    /// The value.
    pub value: f64,
}

/// Reads every sample line of `text`. A line that cannot be read is skipped and counted.
pub fn parse(text: &str) -> (Vec<Sample>, usize) {
    let mut samples = Vec::new();
    let mut bad = 0;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match parse_line(line) {
            Some(s) => samples.push(s),
            None => bad += 1,
        }
    }
    (samples, bad)
}

fn parse_line(line: &str) -> Option<Sample> {
    let name_end = line
        .find(|c: char| c == '{' || c.is_whitespace())
        .unwrap_or(line.len());
    let name = &line[..name_end];
    if !valid_name(name) {
        return None;
    }
    let mut rest = &line[name_end..];
    let mut labels = Vec::new();
    if let Some(after) = rest.strip_prefix('{') {
        let (parsed, tail) = parse_labels(after)?;
        labels = parsed;
        rest = tail;
    }
    // Drop an exemplar, then read the value (the timestamp, if any, is ignored: the
    // agent stamps every sample with the time it read it).
    let rest = rest.split(" # ").next().unwrap_or("");
    let value_text = rest.split_whitespace().next()?;
    let value = parse_value(value_text)?;
    Some(Sample {
        name: name.to_string(),
        labels,
        value,
    })
}

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' || c == ':' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ':')
}

fn parse_value(text: &str) -> Option<f64> {
    match text {
        "+Inf" | "Inf" => Some(f64::INFINITY),
        "-Inf" => Some(f64::NEG_INFINITY),
        "NaN" => Some(f64::NAN),
        _ => text.parse().ok(),
    }
}

/// Reads `name="value",…}` and returns the labels and what follows the `}`.
fn parse_labels(mut s: &str) -> Option<(Vec<(String, String)>, &str)> {
    let mut labels = Vec::new();
    loop {
        s = s.trim_start();
        if let Some(tail) = s.strip_prefix('}') {
            return Some((labels, tail));
        }
        let eq = s.find('=')?;
        let name = s[..eq].trim();
        if !valid_name(name) {
            return None;
        }
        s = s[eq + 1..].trim_start().strip_prefix('"')?;
        let mut value = String::new();
        let mut chars = s.char_indices();
        let end = loop {
            let (i, c) = chars.next()?;
            match c {
                '"' => break i,
                '\\' => match chars.next()?.1 {
                    'n' => value.push('\n'),
                    other => value.push(other),
                },
                other => value.push(other),
            }
        };
        labels.push((name.to_string(), value));
        s = s[end + 1..].trim_start();
        if let Some(tail) = s.strip_prefix(',') {
            s = tail;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_openmetrics_from_b2() {
        let text = "# HELP b2_peers Peers.\n# TYPE b2_peers gauge\nb2_peers 3\n\
                    b2_links{transport=\"ble\"} 2\n\
                    b2_build_info{version=\"0.32.0\",commit=\"abc\"} 1\n# EOF\n";
        let (s, bad) = parse(text);
        assert_eq!(bad, 0);
        assert_eq!(s.len(), 3);
        assert_eq!(s[1].labels, vec![("transport".into(), "ble".into())]);
        assert_eq!(s[2].labels.len(), 2);
    }

    #[test]
    fn reads_escapes_timestamps_and_specials() {
        let text = "x{a=\"q\\\"uote\\\\ \\n\",b=\"c\",} 1.5 1700000000000\n\
                    h_bucket{le=\"+Inf\"} 7\nn NaN\nbad line here\n";
        let (s, bad) = parse(text);
        assert_eq!(bad, 1);
        assert_eq!(s[0].labels[0].1, "q\"uote\\ \n");
        assert_eq!(s[0].value, 1.5);
        assert_eq!(s[1].labels[0].1, "+Inf");
        assert!(s[2].value.is_nan());
    }

    #[test]
    fn skips_exemplars() {
        let (s, _) = parse("r_bucket{le=\"1\"} 4 # {trace_id=\"x\"} 0.5\n");
        assert_eq!(s[0].value, 4.0);
    }
}
