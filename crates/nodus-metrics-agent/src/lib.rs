// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
//! The parts of `nodus-metrics-agent` that the other programs of nodus-metrics reuse:
//! the text format reader, the closed lists, the files of targets and the remote write
//! protocol.

pub mod expo;
pub mod filter;
pub mod remote;
pub mod targets;
