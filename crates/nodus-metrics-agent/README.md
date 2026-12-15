# nodus-metrics-agent

Reads the `/metrics` endpoints of the services of a server, keeps only a closed list of
metrics, and sends them to the NodusRetis supervision (Prometheus remote write). It opens
no listening port.

French version: [`README.fr.md`](README.fr.md). Install: [`docs/operators/guide.md`](../../docs/operators/guide.md).

## Commands

| Command | What it does |
| --- | --- |
| `nodus-metrics-agent run --config agent.toml` | Reads and sends, without end. |
| `nodus-metrics-agent show --config agent.toml` | Reads once and prints exactly what would leave. Sends nothing. |
| `nodus-metrics-agent lists [name]` | Prints the names of the built-in lists, or one list. |
| `nodus-metrics-agent relabel` | Prints the rule of the receiver that keeps only the metrics of the built-in lists. |

Settings: [`agent.example.toml`](agent.example.toml). The token comes from the environment
only: `NODUS_METRICS_TOKEN`. Log level: `NODUS_METRICS_LOG` (default `info`).

## Operating

### Inputs

- The targets of the settings file, and only them: one `[[target]]` per endpoint, with an
  address `http://…`, `https://…`, `unix:/path` or `file:/path` (a file in the text
  format that another program writes; absolute path). The agent never searches for
  targets. A text over 16 MiB is not read.
- Targets that come and go (for example the instances of the demonstration, which live
  5 minutes): a `[[target_file]]` names a file that another program writes, in the
  `file_sd` format of Prometheus (`[{"targets": ["host:port"], "labels": {…}}]`). Each
  target is read at `http://host:port/metrics`. The file is read again at each reading;
  a missing file means no target; a wrong file is refused and the last good one stays.
  Only the labels named in `labels` leave; the address of a target never leaves.
- A target that needs a token for reading names an environment variable in `token_env`
  (sent as `Authorization: Bearer`).
- Each target has a list: a built-in list (`relay`, `blossom`, `b2`, `host`,
  `jupyterhub`, `b2-usage`, `geo-lists`) or the path of a list of the operator (TOML).
- At the start, the agent stops with a clear message when the settings, a list, a file
  of targets or a token named by `token_env` is wrong, and when `NODUS_METRICS_TOKEN` is
  empty (`run`). When the receiver refuses the token, the log says so.
- A target is read every `interval` (default 30 s, at least 5 s), with a time limit of
  `interval` or 10 s, the shorter.
- The settings file is read again when it changes. A wrong file is refused and the agent
  keeps its settings.

### Data kept and updates

| Data | Where | Updated |
| --- | --- | --- |
| Readings not sent yet | Memory only | At each reading; dropped once sent, or after `keep` (default 6 h). |
| Settings | The settings file (read only) | By the operator. |
| Files of targets | Read only; written by another program | At each reading. |

The agent writes nothing on disk. A restart drops the readings not sent.

### Metrics

The agent opens no endpoint. It adds to what it sends, for each target:

- `up{job,instance}`: 1 when the target answered, 0 otherwise. For a target of a file:
  sent only when it answered (it may not be up yet, or already gone), with the labels of
  the file;
- `nodus_metrics_agent_build_info{version,commit}`: 1 (e.g. `0.2.0`, `f0b46e516ff6`);
- `nodus_metrics_agent_targets`: the targets read in this reading;
- `nodus_metrics_agent_last_send_seconds`: the time of the last sending that the receiver
  accepted (seconds since 1970; 0 before the first).

The supervision raises an alert when the series of an agent stop arriving (5 min), and
shows, for each agent, the time since its last reading arrived (dashboard « Overview »).

The supervision shows them on the dashboard « The supervision itself ».

### Manual

This README, `nodus-metrics-agent --help`, and the man page
[`docs/man/nodus-metrics-agent.md`](docs/man/nodus-metrics-agent.md).

### Data management

- Retention: in memory, until sent, or `keep` at most. Nothing on disk.
- Purge: none needed. Readings older than `keep` are dropped, oldest first.
- Deduplication and compaction: the labels outside the list are removed, then the series
  that become identical are summed. A series whose label looks like an IP address, an
  e-mail, a Nostr key or a 64-digit hexadecimal value is refused.
- Formats: reads the Prometheus or OpenMetrics text format; sends Prometheus remote write
  1.0 (protobuf, snappy), at most 20 000 series per request.

### Recommendations and estimates

Measured on 2026-12-03 (release build, Linux x86_64), with a relay target and a Blossom
target: 455 series read, 94 sent per reading.

| Resource | Measured | For 30 s readings |
| --- | --- | --- |
| Memory | 8.5 MB while the receiver answers; about 0.13 MB more per reading waiting | 8.5 MB; up to about 100 MB after 6 h without the receiver (`keep = "6h"`) |
| Processor | About 3 ms per reading | Less than 0.1 % of one core |
| Network | About 1.5 kB per sending (compressed) | About 180 kB per hour, 4.5 MB per day, plus HTTPS |
| Disk | None | None |

- Keep the default `interval` (30 s). A shorter interval sends more for no use, except
  for targets that live a few minutes: the demonstration uses 15 s (20 readings in the
  5 minutes of a visit).
- On a small machine, lower `keep` (for example `"1h"`): the memory of the readings waiting
  goes down in proportion.
- Run `show` after each change of the settings, to see what leaves.
