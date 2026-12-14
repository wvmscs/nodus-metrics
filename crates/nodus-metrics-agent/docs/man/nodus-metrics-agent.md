<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# nodus-metrics-agent - send the metrics of a server to the NodusRetis supervision

## SYNOPSIS

`nodus-metrics-agent` *command* [`--config` *file*]

## DESCRIPTION

The agent reads the `/metrics` endpoints given in its settings file, keeps only the
metrics of a closed list, removes the other labels, refuses any series that looks like an
address or a key, and sends the rest to the supervision. It opens no port and writes
nothing on disk.

## COMMANDS

- `run`: Read every `interval` and send, without end. The settings file is read again when it changes. A wrong file is refused and the agent keeps its settings.
- `show`: Read once and print exactly what would be sent, one series per line. Send nothing.
- `lists [name]`: Print the names of the built-in lists, or the list *name*.
- `relabel`: Print the rule that the receiver of the supervision uses to keep only the metrics of the built-in lists.

## OPTIONS

- `--config` *file*: Settings file, for `run` and `show`. Short form `-c`. Default: `NODUS_METRICS_CONFIG`, else `agent.toml`.

## SETTINGS FILE

- `instance`: The name of this server in the supervision.
- `interval`: Time between two readings. Default `30s`, at least `5s`.
- `keep`: How long readings wait when the supervision does not answer. Default `6h`.
- `[send] url`: The address of the supervision.
- `[send] proxy`: An optional SOCKS proxy, for example `socks5h://127.0.0.1:9050`.
- `[send] timeout`: The time limit of one sending. Default `20s`.
- `[[target]] job`: The name of one endpoint to read.
- `[[target]] url`: Its address: `http://…`, `https://…`, `unix:/path`, or `file:/path` (a file in the text format that another program writes; absolute path, no token). Over 16 MiB: not read.
- `[[target]] list`: Its list: a built-in name, or the path of a TOML list.
- `[[target]] token_env`: The name of an environment variable that holds a token for reading this endpoint. Optional.
- `[[target_file]] job`: The name of the targets of a file that another program writes.
- `[[target_file]] path`: The file, in the `file_sd` format of Prometheus. Read again at each reading. Missing: no target.
- `[[target_file]] list`: The list of these targets.
- `[[target_file]] labels`: The labels of the file that leave, for example `session`. The address of a target never leaves.
- `[[target_file]] token_env`: As for `[[target]]`.

## ENVIRONMENT

- `NODUS_METRICS_TOKEN`: The token of this server. Never in the settings file. `run` stops when it is empty.
- `NODUS_METRICS_CONFIG`: The settings file, when `--config` is not given.
- `NODUS_METRICS_LOG`: Log level. Default `info`.

## FILES

- `agent.toml`: The settings. Example: `agent.example.toml`.

## EXAMPLES

See what would leave the server, then the metrics of the relay that may leave:

```sh
nodus-metrics-agent show --config agent.toml
nodus-metrics-agent lists relay
```

## SEE ALSO

The `README.md` of the agent (section « Operating ») and `docs/operators/guide.md` of
nodus-metrics.
