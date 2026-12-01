// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The settings, the queries and the files.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use chrono::{Datelike, NaiveDate};
use serde::Deserialize;
use serde_json::{json, Value};

/// `datasets.toml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// SPDX identifier of the licence (`CC-BY-4.0`).
    pub licence: String,
    /// Address of the licence text.
    pub licence_url: String,
    /// Who publishes the data.
    pub publisher: String,
    /// Address of the page that presents the data.
    #[serde(default)]
    pub homepage: String,
    /// Time of the daily writing, UTC, `HH:MM`.
    #[serde(default = "default_at")]
    pub at: String,
    /// A cell with a `count_query` is written only from this count.
    #[serde(default = "default_min")]
    pub min_contributions: f64,
    pub dataset: Vec<Dataset>,
}

/// One dataset: one folder, one `daily.csv`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dataset {
    /// Lower-case letters, digits and `-`.
    pub name: String,
    pub title: String,
    pub description: String,
    pub column: Vec<Column>,
}

/// One column: a query evaluated at the end of each hour.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Column {
    pub name: String,
    pub description: String,
    /// The unit, in words (`connections`, `bytes`, `events per second`).
    pub unit: String,
    /// The query (PromQL / MetricsQL), on the "public:…" series only.
    pub query: String,
    /// The number of contributions behind the value (voluntary reports).
    #[serde(default)]
    pub count_query: Option<String>,
}

fn default_at() -> String {
    "00:20".into()
}
fn default_min() -> f64 {
    20.0
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
        let cfg: Config =
            toml::from_str(&text).with_context(|| format!("read {}", path.display()))?;
        for d in &cfg.dataset {
            if d.name.is_empty()
                || !d
                    .name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            {
                bail!("dataset {:?}: lower-case letters, digits and -", d.name);
            }
            for c in &d.column {
                if !c.query.contains("public:") {
                    bail!("{}.{}: a query reads only public:… series", d.name, c.name);
                }
            }
        }
        Ok(cfg)
    }
}

/// The first day to write: the day of the first start, kept in `<out>/.since`.
pub fn since(out: &Path) -> Result<NaiveDate> {
    let f = out.join(".since");
    if let Ok(t) = fs::read_to_string(&f) {
        return Ok(t.trim().parse()?);
    }
    fs::create_dir_all(out)?;
    let today = chrono::Utc::now().date_naive();
    fs::write(&f, today.to_string())?;
    Ok(today)
}

/// Writes the files.
pub struct Writer<'a> {
    cfg: &'a Config,
    source: String,
    out: PathBuf,
    http: reqwest::Client,
}

impl<'a> Writer<'a> {
    pub fn new(cfg: &'a Config, source: &str, out: &Path) -> Result<Self> {
        Ok(Self {
            cfg,
            source: source.trim_end_matches('/').to_string(),
            out: out.to_path_buf(),
            http: reqwest::Client::builder().no_proxy().build()?,
        })
    }

    fn daily(&self, d: &Dataset) -> PathBuf {
        self.out.join(&d.name).join("daily.csv")
    }

    /// Every dataset has a row for `day`.
    pub fn is_written(&self, day: NaiveDate) -> bool {
        let key = format!("{day},");
        self.cfg.dataset.iter().all(|d| {
            fs::read_to_string(self.daily(d))
                .map(|t| t.lines().any(|l| l.starts_with(&key)))
                .unwrap_or(false)
        })
    }

    /// The values of `query` at the end of each hour of `day` (24 values; `None`: no
    /// value). The query must give one series at most.
    async fn hours(&self, query: &str, day: NaiveDate) -> Result<Vec<Option<f64>>> {
        let start = day
            .and_hms_opt(1, 0, 0)
            .expect("valid")
            .and_utc()
            .timestamp();
        let end = start + 23 * 3600;
        let v: Value = self
            .http
            .get(format!("{}/api/v1/query_range", self.source))
            .query(&[
                ("query", query.to_string()),
                ("start", start.to_string()),
                ("end", end.to_string()),
                ("step", "3600".to_string()),
            ])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let result = v["data"]["result"].as_array().cloned().unwrap_or_default();
        if result.len() > 1 {
            bail!(
                "{query}: {} series, one expected (add sum(…))",
                result.len()
            );
        }
        let mut out = vec![None; 24];
        if let Some(series) = result.first() {
            for p in series["values"].as_array().into_iter().flatten() {
                let t = p[0].as_f64().unwrap_or(0.0) as i64;
                let i = ((t - start) / 3600) as usize;
                if let (Some(slot), Some(x)) = (
                    out.get_mut(i),
                    p[1].as_str().and_then(|s| s.parse::<f64>().ok()),
                ) {
                    if x.is_finite() {
                        *slot = Some(x);
                    }
                }
            }
        }
        Ok(out)
    }

    /// Writes the hourly file and the daily row of `day` for every dataset.
    pub async fn write_day(&self, day: NaiveDate) -> Result<()> {
        for d in &self.cfg.dataset {
            let mut cols = Vec::new();
            for c in &d.column {
                let mut values = self.hours(&c.query, day).await?;
                if let Some(q) = &c.count_query {
                    let counts = self.hours(q, day).await?;
                    for (v, n) in values.iter_mut().zip(counts) {
                        if n.unwrap_or(0.0) < self.cfg.min_contributions {
                            *v = None;
                        }
                    }
                }
                cols.push(values);
            }
            let dir = self.out.join(&d.name).join(format!("{:04}", day.year()));
            fs::create_dir_all(&dir)?;
            let mut text = String::from("time");
            for c in &d.column {
                text.push(',');
                text.push_str(&c.name);
            }
            text.push('\n');
            for h in 0..24 {
                let t = day.and_hms_opt(h as u32, 0, 0).expect("valid").and_utc()
                    + chrono::Duration::hours(1);
                text.push_str(&t.format("%Y-%m-%dT%H:%M:%SZ").to_string());
                for col in &cols {
                    text.push(',');
                    text.push_str(&cell(col[h]));
                }
                text.push('\n');
            }
            write_atomic(&dir.join(format!("{day}.csv")), text.as_bytes())?;

            let daily = self.daily(d);
            let mut rows = fs::read_to_string(&daily).unwrap_or_default();
            if rows.is_empty() {
                rows.push_str("date");
                for c in &d.column {
                    rows.push(',');
                    rows.push_str(&c.name);
                }
                rows.push('\n');
            }
            let key = format!("{day},");
            if !rows.lines().any(|l| l.starts_with(&key)) {
                let mut row = day.to_string();
                for col in &cols {
                    let xs: Vec<f64> = col.iter().flatten().copied().collect();
                    let mean = (!xs.is_empty()).then(|| xs.iter().sum::<f64>() / xs.len() as f64);
                    row.push(',');
                    row.push_str(&cell(mean));
                }
                let mut lines: Vec<&str> = rows.lines().collect();
                let header = lines.remove(0).to_string();
                lines.push(&row);
                lines.sort_unstable();
                rows = format!("{header}\n{}\n", lines.join("\n"));
                write_atomic(&daily, rows.as_bytes())?;
            }
            if day.day() == 1 {
                self.archive(d, day.pred_opt().expect("valid"))?;
            }
        }
        Ok(())
    }

    /// `<dataset>/archives/<YYYY-MM>.tar.gz`: the hourly files of the month of `day`.
    fn archive(&self, d: &Dataset, day: NaiveDate) -> Result<()> {
        let month = format!("{:04}-{:02}", day.year(), day.month());
        let dir = self.out.join(&d.name).join(format!("{:04}", day.year()));
        let mut files: Vec<PathBuf> = fs::read_dir(&dir)
            .map(|r| r.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        files.retain(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&month) && n.ends_with(".csv"))
        });
        if files.is_empty() {
            return Ok(());
        }
        files.sort();
        let adir = self.out.join(&d.name).join("archives");
        fs::create_dir_all(&adir)?;
        let mut buf = Vec::new();
        {
            let gz = flate2::write::GzEncoder::new(&mut buf, flate2::Compression::default());
            let mut tar = tar::Builder::new(gz);
            for f in &files {
                let name = f.file_name().expect("file");
                tar.append_path_with_name(f, Path::new(&month).join(name))?;
            }
            tar.into_inner()?.finish()?;
        }
        write_atomic(&adir.join(format!("{month}.tar.gz")), &buf)
    }

    /// `datapackage.json` (Frictionless Data Package v1) and `LICENCE.txt`.
    pub fn write_package(&self) -> Result<()> {
        fs::create_dir_all(&self.out)?;
        let licence = json!([{
            "name": self.cfg.licence,
            "path": self.cfg.licence_url,
            "title": self.cfg.licence,
        }]);
        let mut resources = Vec::new();
        for d in &self.cfg.dataset {
            let mut fields = vec![json!({"name": "date", "type": "date",
                "description": "Day, UTC"})];
            let mut hourly = vec![json!({"name": "time", "type": "datetime",
                "description": "End of the hour, UTC"})];
            for c in &d.column {
                let f = json!({"name": c.name, "type": "number",
                    "description": format!("{} ({})", c.description, c.unit)});
                fields.push(f.clone());
                hourly.push(f);
            }
            resources.push(json!({
                "name": format!("{}-daily", d.name),
                "title": format!("{}: one row per day", d.title),
                "description": format!("{} Mean of the 24 hourly values.", d.description),
                "path": format!("{}/daily.csv", d.name),
                "format": "csv", "mediatype": "text/csv", "encoding": "utf-8",
                "schema": {"fields": fields, "missingValues": [""]},
            }));
            resources.push(json!({
                "name": format!("{}-hourly", d.name),
                "title": format!("{}: one file per day, one row per hour", d.title),
                "description": format!("{} Files {}/<YYYY>/<YYYY-MM-DD>.csv; monthly archives in {}/archives/.",
                    d.description, d.name, d.name),
                "path": format!("{}/", d.name),
                "format": "csv", "mediatype": "text/csv", "encoding": "utf-8",
                "schema": {"fields": hourly, "missingValues": [""]},
            }));
        }
        let pkg = json!({
            "name": "nodusretis-network",
            "title": "NodusRetis: state of the network",
            "description": "Totals of the NodusRetis servers, of the operators who give their \
                figures, and of the voluntary reports of B2 users. No value names a person or \
                an address. A value from voluntary reports is given only when it comes from at \
                least min_contributions reports; otherwise the cell is empty.",
            "homepage": self.cfg.homepage,
            "licenses": licence,
            "contributors": [{"title": self.cfg.publisher, "role": "publisher"}],
            "min_contributions": self.cfg.min_contributions,
            "resources": resources,
        });
        write_atomic(
            &self.out.join("datapackage.json"),
            serde_json::to_string_pretty(&pkg)?.as_bytes(),
        )?;
        write_atomic(
            &self.out.join("LICENCE.txt"),
            format!(
                "These data are published by {} under the licence {}:\n{}\n\n\
                 Cite the source: \"{}\".\n",
                self.cfg.publisher, self.cfg.licence, self.cfg.licence_url, self.cfg.publisher
            )
            .as_bytes(),
        )
    }
}

fn cell(v: Option<f64>) -> String {
    match v {
        Some(x) if x.fract() == 0.0 && x.abs() < 1e15 => format!("{}", x as i64),
        Some(x) => format!("{x:.6}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string(),
        None => String::new(),
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension("tmp");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells() {
        assert_eq!(cell(Some(3.0)), "3");
        assert_eq!(cell(Some(0.25)), "0.25");
        assert_eq!(cell(None), "");
    }

    #[test]
    fn the_example_is_valid() {
        let p = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../deploy/public/opendata/datasets.toml"
        );
        let cfg = Config::load(Path::new(p)).unwrap();
        assert!(!cfg.dataset.is_empty());
    }

    #[test]
    fn refuses_a_private_query() {
        let t = "licence='x'\nlicence_url='u'\npublisher='p'\n[[dataset]]\nname='a'\ntitle='t'\n\
                 description='d'\n[[dataset.column]]\nname='c'\ndescription='d'\nunit='u'\n\
                 query='up'\n";
        let p = std::env::temp_dir().join("nm-opendata-private.toml");
        fs::write(&p, t).unwrap();
        assert!(Config::load(&p).is_err());
    }
}
