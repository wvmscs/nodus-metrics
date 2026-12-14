// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! Reads one `/metrics` endpoint: HTTP(S), HTTP over a Unix socket, or a file.

use std::time::Duration;

use anyhow::{bail, Context, Result};

/// The largest text read from one target. A page of metrics is some kilobytes; a bigger
/// text is refused (the target counts as not read), so that a wrong target cannot fill the
/// memory of the agent.
pub const MAX_BYTES: usize = 16 * 1024 * 1024;

const ACCEPT: &str = "application/openmetrics-text;version=1.0.0,text/plain;version=0.0.4;q=0.5";

/// Reads the text of `url`, with a bearer token when one is given.
pub async fn fetch(
    client: &reqwest::Client,
    url: &str,
    token: Option<&str>,
    timeout: Duration,
) -> Result<String> {
    if let Some(path) = url.strip_prefix("file:") {
        return tokio::time::timeout(timeout, fetch_file(path))
            .await
            .context("time limit")?;
    }
    if let Some(path) = url.strip_prefix("unix:") {
        return tokio::time::timeout(timeout, fetch_unix(path, token))
            .await
            .context("time limit")?;
    }
    let mut req = client.get(url).header("Accept", ACCEPT).timeout(timeout);
    if let Some(t) = token {
        req = req.bearer_auth(t);
    }
    let mut resp = req.send().await?;
    if !resp.status().is_success() {
        bail!("HTTP {}", resp.status());
    }
    let mut body = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        body.extend_from_slice(&chunk);
        too_big(body.len())?;
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}

/// Fails when `len` is over [`MAX_BYTES`].
fn too_big(len: usize) -> Result<()> {
    if len > MAX_BYTES {
        bail!("more than {MAX_BYTES} bytes");
    }
    Ok(())
}

/// Reads a file that another program writes (it replaces it at once, by a rename).
async fn fetch_file(path: &str) -> Result<String> {
    let path = path.to_string();
    tokio::task::spawn_blocking(move || read_file(&path)).await?
}

/// Reads at most [`MAX_BYTES`] + 1 bytes: a bigger file is refused without reading it all.
fn read_file(path: &str) -> Result<String> {
    use std::io::Read;
    let file = std::fs::File::open(path).with_context(|| format!("read {path}"))?;
    let mut body = Vec::new();
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut body)
        .with_context(|| format!("read {path}"))?;
    too_big(body.len())?;
    Ok(String::from_utf8_lossy(&body).into_owned())
}

#[cfg(unix)]
async fn fetch_unix(path: &str, token: Option<&str>) -> Result<String> {
    use http_body_util::{BodyExt, Empty};
    use hyper::body::Bytes;
    use hyper_util::rt::TokioIo;

    let stream = tokio::net::UnixStream::connect(path)
        .await
        .with_context(|| format!("connect {path}"))?;
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream)).await?;
    tokio::spawn(conn);
    let mut req = hyper::Request::get("/metrics")
        .header("Host", "localhost")
        .header("Accept", ACCEPT);
    if let Some(t) = token {
        req = req.header("Authorization", format!("Bearer {t}"));
    }
    let req = req.body(Empty::<Bytes>::new())?;
    let resp = sender.send_request(req).await?;
    if !resp.status().is_success() {
        bail!("HTTP {}", resp.status());
    }
    let body = http_body_util::Limited::new(resp.into_body(), MAX_BYTES)
        .collect()
        .await
        .map_err(|e| anyhow::anyhow!("{e}"))?
        .to_bytes();
    Ok(String::from_utf8_lossy(&body).into_owned())
}

#[cfg(not(unix))]
async fn fetch_unix(_path: &str, _token: Option<&str>) -> Result<String> {
    bail!("unix: targets exist only on Linux and macOS")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str, len: usize) -> String {
        let path = std::env::temp_dir().join(name);
        let mut text = String::from("geo_lists_relays_total 12\n");
        text.push_str(&"#".repeat(len.saturating_sub(text.len())));
        std::fs::write(&path, text).unwrap();
        path.to_str().unwrap().to_string()
    }

    #[tokio::test]
    async fn reads_a_file_target() {
        let client = reqwest::Client::new();
        let url = format!("file:{}", temp("nm-fetch-small.prom", 0));
        let text = fetch(&client, &url, None, Duration::from_secs(5))
            .await
            .unwrap();
        assert!(text.starts_with("geo_lists_relays_total 12"));
    }

    #[tokio::test]
    async fn refuses_a_missing_or_too_big_file() {
        let client = reqwest::Client::new();
        let missing = std::env::temp_dir().join("nm-fetch-never-written.prom");
        let url = format!("file:{}", missing.to_str().unwrap());
        let e = fetch(&client, &url, None, Duration::from_secs(5))
            .await
            .unwrap_err();
        assert!(format!("{e:#}").contains("read"), "{e:#}");

        let url = format!("file:{}", temp("nm-fetch-big.prom", MAX_BYTES + 1));
        let e = fetch(&client, &url, None, Duration::from_secs(5))
            .await
            .unwrap_err();
        assert!(e.to_string().contains("more than"), "{e}");
        let url = format!("file:{}", temp("nm-fetch-limit.prom", MAX_BYTES));
        assert!(fetch(&client, &url, None, Duration::from_secs(5))
            .await
            .is_ok());
    }
}
