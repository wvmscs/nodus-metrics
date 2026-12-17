<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Nostr event kind of the usage report: 9420

NodusRetis (B2) is a messaging system for anonymous, encrypted and moderated exchanges.
A NodusRetis node can send, once per week, a short and anonymous report of its use: which
transports it used, how many peers it saw, how many messages it sent. The user turns this
on; it is off by default. The collector of this repository counts the reports and
publishes weekly totals only.

Kind 9420 is the inner event (the rumor) of this report. It is never published alone: it
always travels inside a NIP-59 gift wrap (kind 1059) addressed to the collector.

The full contract between the node and the collector is in
[`usage-report.md`](usage-report.md). The list of every NodusRetis kind is in
[nodusretis-org](https://github.com/wvmscs/nodusretis-org/blob/main/docs/nostr-kinds.md).

## Event

| Field | Value |
| --- | --- |
| `kind` | 9420. A rumor: not signed, never published alone. |
| `pubkey` | A seal key: a new key for this report only. It never is the identity of the node. |
| `tags` | One NIP-13 tag only: `["nonce", <n>, "20"]`. The ID of the rumor has at least 20 leading zero bits. |
| `created_at` | The time of the sending. The gift wrap hides it. |
| `content` | A JSON object with exactly the fields below. |

| Field | Values |
| --- | --- |
| `v` | `1` |
| `week` | ISO week of the report, `YYYY-Www` |
| `version` | Version of the node, `major.minor` |
| `platform` | `ios`, `android`, `macos`, `linux`, `windows`, `web`, `other` |
| `tor` | `on`, `off` |
| `ble` | `yes`, `no` (a Bluetooth link was open this week) |
| `nostr` | `yes`, `no` (a Nostr relay was used this week) |
| `direct` | `yes`, `no` (a direct link was open this week) |
| `peers` | `0`, `1-5`, `6-20`, `21+` |
| `messages` | `0`, `1-10`, `11-100`, `101+` |
| `relays_reachable` | `0-25`, `26-50`, `51-75`, `76-100` |
| `energy` | `full`, `eco`, `auto` |

The report has no identifier: no key of the user, no nickname, no channel, no place, no
precise time. Before it leaves, the node replaces each value except `v`, `week` and
`version`, with a probability of 0.25, by a random value of the same field. Thus one report
alone proves nothing about its sender.

## Wrapping

1. Seal (kind 13): the rumor, encrypted with NIP-44 from the seal key to the collector
   key, signed by the seal key.
2. Gift wrap (kind 1059): the seal, encrypted with NIP-44 from another one-time key to the
   collector key, with `["p", <collector key>]` and a `created_at` moved back by a random
   time of up to 2 days.

The relays see only a gift wrap to the collector. The collector checks the fields and the
proof of work, counts the report in the totals of its week, and forgets it.
