<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# nodus-metrics-agent(1)

## NAME

nodus-metrics-agent - send the metrics of a server to the NodusRetis supervision

## SYNOPSIS

`nodus-metrics-agent run` [`--config` *file*]

`nodus-metrics-agent show` [`--config` *file*]

`nodus-metrics-agent lists` [*name*]

`nodus-metrics-agent relabel`

## DESCRIPTION

The agent reads the `/metrics` endpoints given in its settings file, keeps only the
metrics of a closed list, removes the other labels, refuses any series that looks like an
address or a key, and sends the rest to the supervision. It opens no port and writes
nothing on disk.

## COMMANDS

`run`
: Read every `interval` and send, without end. The settings file is read again when it
  changes; a wrong file is refused and the agent keeps its settings.

`show`
: Read once and print exactly what would be sent, one series per line. Send nothing.

`lists` [*name*]
: Print the names of the built-in lists, or the list *name*.

`relabel`
: Print the rule that the receiver of the supervision uses to keep only the metrics of the
  built-in lists.

## OPTIONS

`-c`, `--config` *file*, `NODUS_METRICS_CONFIG`
: The settings file. Default: `agent.toml`.

## SETTINGS FILE

`instance`
: The name of this server in the supervision.

`interval`
: Time between two readings. Default `30s`, at least `5s`.

`keep`
: How long readings wait when the supervision does not answer. Default `6h`.

`[send]` `url`, `proxy`, `timeout`
: The address of the supervision; an optional SOCKS proxy (`socks5h://…`); the time limit
  of one sending (default `20s`).

`[[target]]` `job`, `url`, `list`
: One endpoint to read (`http://…`, `https://…`, `unix:/path`), its name, and its list
  (built-in name or path of a TOML list).

## ENVIRONMENT

`NODUS_METRICS_TOKEN`
: The token of this server. Never in the settings file.

`NODUS_METRICS_LOG`
: Log level. Default `info`.

## FILES

`agent.toml`
: The settings. Example: `agent.example.toml`.

## EXAMPLES

`NODUS_METRICS_TOKEN=… nodus-metrics-agent show --config agent.toml`
: See what would leave the server.

`nodus-metrics-agent lists relay`
: See the metrics of the relay that may leave.

## SEE ALSO

`README.md` of the agent (section « Operating »), `docs/operators/guide.md` of
nodus-metrics.
