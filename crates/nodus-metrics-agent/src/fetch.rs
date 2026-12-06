// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! Reads one `/metrics` endpoint: HTTP(S), or HTTP over a Unix socket.

use std::time::Duration;

use anyhow::{bail, Context, Result};

const ACCEPT: &str = "application/openmetrics-text;version=1.0.0,text/plain;version=0.0.4;q=0.5";

/// Reads the text of `url`, with a bearer token when one is given.
pub async fn fetch(
    client: &reqwest::Client,
    url: &str,
    token: Option<&str>,
    timeout: Duration,
) -> Result<String> {
    if let Some(path) = url.strip_prefix("unix:") {
        return tokio::time::timeout(timeout, fetch_unix(path, token))
            .await
            .context("time limit")?;
    }
    let mut req = client.get(url).header("Accept", ACCEPT).timeout(timeout);
    if let Some(t) = token {
        req = req.bearer_auth(t);
    }
    let resp = req.send().await?;
    if !resp.status().is_success() {
        bail!("HTTP {}", resp.status());
    }
    Ok(resp.text().await?)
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
    let body = resp.into_body().collect().await?.to_bytes();
    Ok(String::from_utf8_lossy(&body).into_owned())
}

#[cfg(not(unix))]
async fn fetch_unix(_path: &str, _token: Option<&str>) -> Result<String> {
    bail!("unix: targets exist only on Linux and macOS")
}
