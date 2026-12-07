# Guidelines for agents (and contributors)

This repository holds the supervision of NodusRetis (B2): the agent, the receiver, the
alerts, the dashboards, the public page, the open data and the collector of the voluntary
B2 reports. The general rules of B2 apply: see `AGENTS.md` in
[wvmscs/nodus-retis](https://github.com/wvmscs/nodus-retis). In short:

1. **SPDX header on every new file**:
   <!-- REUSE-IgnoreStart -->
   `SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)` then
   `SPDX-License-Identifier: GPL-3.0-or-later`,
   <!-- REUSE-IgnoreEnd -->
   or an entry in `REUSE.toml`. `reuse lint` must pass.
2. **No warnings**: `cargo fmt` and `clippy -D warnings` clean. Rust 1.92 minimum.
3. **Repository language: English (UK)**, with `name.fr.md` next to a document when a
   French version is useful. Conversations with the owner may stay in French.
4. **Secrets only through the environment** (tokens, `NM_COLLECTOR_SECRET`): never in
   code, config, tests, logs or commits.
5. **Nothing personal leaves a server.** The agent sends only the metrics of a closed list
   (`crates/nodus-metrics-agent/lists/`); the receiver applies the same list
   (`deploy/private/vmagent/receive-relabel.yml`, made by `nodus-metrics-agent relabel`; a
   test fails when it is out of date). Only the `public:` series leave the private
   supervision. The format of the B2 report (`docs/usage-report.md`) changes on both sides
   at once, with a new version number.
6. **Listening: the administrator chooses.** Never « 127.0.0.1 only » nor a fixed
   address; every port comes from `.env`. The HTTPS proxy is on another machine.
7. **Images prepare their own data folders**; no manual `chown` in a guide. Installation
   uses the published images and the compose files, never `git clone` nor a build on the
   server.
8. **Dashboards are generated**: change `tools/dashboards.py`, then run it;
   `python3 tools/dashboards.py --check` fails when a JSON file is out of date.
9. **CI never starts by itself**; checks run on hiha. Nothing is compiled on the owner's Mac
   without the owner's agreement.
10. One branch per topic, PR to `main`, merged by the owner only.

## Commands

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 tools/dashboards.py --check
python3 tools/series-check.py  # every series read by a rule reaches the storage
tools/rules-test.sh            # the alerts, with vmalert-tool; needs no supervision
                               # (downloads it on Linux amd64; elsewhere set VMALERT_TOOL)
reuse lint
```
