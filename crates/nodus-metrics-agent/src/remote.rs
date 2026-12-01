// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The Prometheus remote write protocol, version 1.0: a `WriteRequest` in protobuf,
//! compressed with snappy (block format), sent by HTTP POST.
//!
//! Every receiver of this protocol accepts it: VictoriaMetrics (`/api/v1/write`),
//! Prometheus (`--web.enable-remote-write-receiver`), Mimir, Thanos.

use prost::Message;

/// `prometheus.WriteRequest` (fields 1 only; metadata is not sent).
#[derive(Clone, PartialEq, Message)]
pub struct WriteRequest {
    #[prost(message, repeated, tag = "1")]
    pub timeseries: Vec<TimeSeries>,
}

/// `prometheus.TimeSeries`.
#[derive(Clone, PartialEq, Message)]
pub struct TimeSeries {
    #[prost(message, repeated, tag = "1")]
    pub labels: Vec<Label>,
    #[prost(message, repeated, tag = "2")]
    pub samples: Vec<RwSample>,
}

/// `prometheus.Label`.
#[derive(Clone, PartialEq, Message)]
pub struct Label {
    #[prost(string, tag = "1")]
    pub name: String,
    #[prost(string, tag = "2")]
    pub value: String,
}

/// `prometheus.Sample`.
#[derive(Clone, PartialEq, Message)]
pub struct RwSample {
    #[prost(double, tag = "1")]
    pub value: f64,
    #[prost(int64, tag = "2")]
    pub timestamp: i64,
}

/// Builds one series: `__name__` first, then the labels sorted by name (the protocol
/// asks for sorted labels).
pub fn series(name: &str, labels: &[(String, String)], value: f64, ts_ms: i64) -> TimeSeries {
    let mut l: Vec<Label> = labels
        .iter()
        .map(|(n, v)| Label {
            name: n.clone(),
            value: v.clone(),
        })
        .collect();
    l.push(Label {
        name: "__name__".into(),
        value: name.into(),
    });
    l.sort_by(|a, b| a.name.cmp(&b.name));
    TimeSeries {
        labels: l,
        samples: vec![RwSample {
            value,
            timestamp: ts_ms,
        }],
    }
}

/// The body of the POST: protobuf, then snappy.
pub fn encode(series: Vec<TimeSeries>) -> Vec<u8> {
    let req = WriteRequest { timeseries: series };
    snap::raw::Encoder::new()
        .compress_vec(&req.encode_to_vec())
        .expect("snappy never fails on a vector")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let s = series("up", &[("job".into(), "relay".into())], 1.0, 42);
        assert_eq!(s.labels[0].name, "__name__");
        let body = encode(vec![s.clone()]);
        let raw = snap::raw::Decoder::new().decompress_vec(&body).unwrap();
        let back = WriteRequest::decode(raw.as_slice()).unwrap();
        assert_eq!(back.timeseries, vec![s]);
    }
}
