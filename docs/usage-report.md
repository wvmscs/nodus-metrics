<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Voluntary report of a B2 node, version 1

This document is the contract between a B2 node (nodus-retis) and
`nodus-metrics-collector`. Both sides follow it exactly.

French version: [`usage-report.fr.md`](usage-report.fr.md).

## Terms

| Term | Meaning |
| --- | --- |
| Report | One message that a node sends once per week, only when its user turns the setting on. |
| Collector | The program that receives the reports and keeps only weekly totals. |
| Collector key | The Nostr public key of the collector (`npub…`). The node reads it from its settings. |
| Rumor | The inner event of a NIP-59 gift wrap. It is not signed. |
| Seal key | A new key that the node makes for one report only, then forgets. |
| Noise | A random change of a value, made by the node before it sends the report. |

## Rules for the node

1. The setting is off by default. The user turns it on. Panic turns it off.
2. The node can show the report of the current week, before the noise (in B2: `b2
   usage-report`, MCP tool `b2_usage_report`).
3. The node sends at most one report per ISO week, at a random time of that week. The
   report describes the complete week before (`week`). A week that is not complete is
   never sent.
4. The report has no identifier: no fingerprint, no PeerId, no nickname, no channel, no
   geohash, no address, no precise time.
5. The node makes a new seal key for each report. It never uses its own identity.
6. The node sends the report through its usual relays (the relays of the project by
   default). When Tor is on, it sends through Tor, never directly.
7. If the sending fails, the node tries again later in the same week. When the week ends
   first, the report is dropped. The node never sends two reports for one week.

## The rumor

- `kind`: 9420.
- `pubkey`: the seal key.
- `tags`: one `nonce` tag (NIP-13) only. The difficulty is 20 bits, and the tag commits to
  it: `["nonce", "<n>", "20"]`. The identifier of the rumor has at least 20 leading zero
  bits.
- `created_at`: the time of the sending (NIP-59 hides it in the wrap).
- `content`: the JSON object below, with exactly these fields.

| Field | Values | Noise |
| --- | --- | --- |
| `v` | `1` | no |
| `week` | ISO week, `YYYY-Www` | no |
| `version` | B2 version, `major.minor` (e.g. `0.32`) | no |
| `platform` | `ios`, `android`, `macos`, `linux`, `windows`, `web`, `other` | yes |
| `tor` | `on`, `off` (the setting) | yes |
| `ble` | `yes`, `no` (a Bluetooth link was open this week) | yes |
| `nostr` | `yes`, `no` (a Nostr relay was used this week) | yes |
| `direct` | `yes`, `no` (a direct link was open this week) | yes |
| `peers` | `0`, `1-5`, `6-20`, `21+` (most peers seen at one time) | yes |
| `messages` | `0`, `1-10`, `11-100`, `101+` (messages sent this week) | yes |
| `relays_reachable` | `0-25`, `26-50`, `51-75`, `76-100` (percent of the relays that answered) | yes |
| `energy` | `full`, `eco`, `auto` (the energy mode used most) | yes |

Example:

```json
{"v":1,"week":"2026-W49","version":"0.32","platform":"ios","tor":"on","ble":"yes",
 "nostr":"yes","direct":"no","peers":"1-5","messages":"11-100",
 "relays_reachable":"76-100","energy":"auto"}
```

## Noise

For each field marked « yes », independently:

1. Draw a random number `r` in [0, 1).
2. If `r < 0.25`, replace the value by a value drawn uniformly among all the values of the
   field (the true value can be drawn again).

The collector corrects the totals. For a field with `k` values, `n` reports and `m`
reports that carry the value `x`, the estimate is `(m − n × 0.25 / k) / 0.75`, kept between
0 and `n`.

## The gift wrap

The node wraps the rumor with NIP-59 for the collector key:

1. Seal (kind 13): the rumor, encrypted with NIP-44 from the seal key to the collector key,
   signed with the seal key.
2. Gift wrap (kind 1059): the seal, encrypted with NIP-44 from a second random key to the
   collector key, with the tag `["p", "<collector key>"]`, and a `created_at` moved back by
   a random time up to 2 days (NIP-59).

## What the collector does

1. It accepts a report only if every field is in its set of values, the proof of work is
   reached, and `week` is the current or the previous ISO week.
2. It counts a gift wrap once, even when several relays give it.
3. It adds the report to the totals of its week, then forgets the report.
4. It keeps the totals of three weeks at most.
5. For the last complete week, it gives a value only when it comes from at least 20
   reports (decision D12). A value under 20 is never sent and never published.
