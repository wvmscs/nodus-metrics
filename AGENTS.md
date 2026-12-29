# Guidelines for agents (and contributors)

This repository holds the supervision of NodusRetis (B2): the agent, the receiver, the
alerts, the dashboards, the public page, the open data and the collector of the voluntary
B2 reports.

## Rules of NodusRetis

nodus-retis is a private repository, so these rules are copied here.

<!-- common-rules:begin rules=1,2,3,5,6,8,11 -->
This copy is kept identical to the rules of the same numbers in `AGENTS.md` of
nodus-retis. Do not change it here: change the source, then run
`scripts/common-rules.py write` of nodus-retis.

- **Rule 1.** **SPDX header on every new file**, in the file's comment syntax, as at the top of this
  file:
  <!-- REUSE-IgnoreStart -->
  `SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)` then
  `SPDX-License-Identifier: GPL-3.0-or-later`.
  <!-- REUSE-IgnoreEnd -->
  Code taken from a third party also keeps its copyright and licence (see
  `THIRD_PARTY.md`). A file that cannot hold a comment (JSON…) goes into `REUSE.toml`.
  `reuse lint` must pass.
- **Rule 2.** **No warnings**: `cargo fmt` and `clippy -D warnings` clean.
- **Rule 3.** **Rust 1.92 minimum** (workspace `rust-version`); no pinned toolchain
  (`rust-toolchain.toml`) without a reason documented in `docs/decisions/`.
- **Rule 5.** **Secrets only through the environment** (`B2_NOSTR_RELAYS`,
  `B2_MATRIX_TOKEN`, `B2_DISCORD_TOKEN`, `B2_PIN`, `B2_ADMIN_KEY`, `B2_WEB_CODE`, `B2_CONTROL_KEY`, `B2_AI_KEY`): never in code, `config.toml`, tests,
  logs or commit messages. Test fleet host names stay in `~/.config/b2/parc.toml` and
  `~/.ssh/config`, outside the repository.
- **Rule 6.** Security: Tor is a user setting (yes or no), **on by default**. Internet exchanges
  (Nostr) go through Tor, except in cases that are documented and that the user is told
  about first (e.g. map data). The user can always choose not to use Tor. The app never
  refuses to start because Tor is not available. Unless the user chose otherwise, the
  Internet exchanges wait until Tor is back: B2 never falls back to a direct connection.
  Tor encrypts nothing: it hides the link between the
  sender's IP address and the receiver, and the network operator can see that Tor is
  used. Never write « in clear » or « secure » about Tor; say « through Tor » or « without
  Tor »
  ([`docs/decisions/2026-11-22-tor-user-setting.md`](https://github.com/wvmscs/nodus-retis/blob/main/docs/decisions/2026-11-22-tor-user-setting.md));
  panic is a real wipe; an AI moderator has the rights it is given, like a human
  moderator: an AI given the right to ban bans without a human confirmation; every ban is
  logged
  ([`docs/decisions/2026-11-04-autonomous-ai-moderator.md`](https://github.com/wvmscs/nodus-retis/blob/main/docs/decisions/2026-11-04-autonomous-ai-moderator.md)).
- **Rule 8.** **Repository language: English (UK).** Every new production (documentation, comments,
  messages and logs, commits, PR titles and descriptions) is written directly in English.
  If a PR contains another language, it also carries the English translation: a separate
  English document next to the original (`name.md` in English, `name.<lang>.md` for the
  original, e.g. `name.fr.md`), and an extra English comment line next to a code comment
  in another language. Existing French content is translated progressively, at the latest
  when the repository goes public. Write in simple English (ASD-STE100 style): short
  sentences, one idea per sentence. Conversations with the owner may stay in French.
- **Rule 11.** **Listening: the administrator chooses.** Never implement « 127.0.0.1 only », nor any
  fixed address, path or pipe. Every function that accepts connections takes a list of
  endpoints of `b2-listen` (a network interface, an IP address, a name, every interface,
  a Unix socket or a Windows named pipe), IPv6 first then IPv4, set in `nodusretis.env`
  or the settings and applied at once, without a restart. A default value is allowed;
  it never limits the choice
  ([`docs/decisions/2026-11-30-listening-endpoints.md`](https://github.com/wvmscs/nodus-retis/blob/main/docs/decisions/2026-11-30-listening-endpoints.md)).
<!-- common-rules:end -->

## Rules of this repository

1. **Secrets of this repository** (tokens, `NM_COLLECTOR_SECRET`) follow rule 5.
2. **Nothing personal leaves a server.** The agent sends only the metrics of a closed list
   (`crates/nodus-metrics-agent/lists/`); the receiver applies the same list
   (`deploy/private/vmagent/receive-relabel.yml`, made by `nodus-metrics-agent relabel`; a
   test fails when it is out of date). Only the `public:` series leave the private
   supervision. The format of the B2 report (`docs/usage-report.md`) changes on both sides
   at once, with a new version number.
3. **Ports and addresses** come from `.env` (rule 11). The HTTPS proxy is on another
   machine.
4. **Images prepare their own data folders**; no manual `chown` in a guide. Installation
   uses the published images and the compose files, never `git clone` nor a build on the
   server.
5. **Dashboards are generated**: change `tools/dashboards.py`, then run it;
   `python3 tools/dashboards.py --check` fails when a JSON file is out of date.
6. **Every workflow is started by hand**; checks run on the owner's test machine. Nothing is
   compiled on the owner's Mac without the owner's agreement.
   Exception: `.github/workflows/ci.yml` also starts for a pull request to `main` from a
   fork. It runs on a GitHub-hosted runner, without any secret, with a read-only token. It
   runs only after the maintainer approves it.
7. One branch per topic, PR to `main`, merged by the owner only. A PR stays a draft while
   the agent works on it. The agent marks it « Ready for review » itself when it hands
   it over. A follow-up or a fix goes into the open PR of the topic. Before an agent
   opens a PR, it checks with the agent that coordinates the test runs that no open
   PR covers the same zone of code.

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
