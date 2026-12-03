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
  address `http://…`, `https://…` or `unix:/path`. The agent never searches for targets.
- Each target has a list: a built-in list (`relay`, `blossom`, `b2`, `host`,
  `jupyterhub`, `b2-usage`) or the path of a list of the operator (TOML).
- A target is read every `interval` (default 30 s, at least 5 s), with a time limit of
  `interval` or 10 s, the shorter.
- The settings file is read again when it changes. A wrong file is refused and the agent
  keeps its settings.

### Data kept and updates

| Data | Where | Updated |
| --- | --- | --- |
| Readings not sent yet | Memory only | At each reading; dropped once sent, or after `keep` (default 6 h). |
| Settings | The settings file (read only) | By the operator. |

The agent writes nothing on disk. A restart drops the readings not sent.

### Metrics

The agent opens no endpoint. It adds to what it sends, for each target:

- `up{job,instance}`: 1 when the target answered, 0 otherwise;
- `nodus_metrics_agent_build_info{version}`: 1.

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

- Keep the default `interval` (30 s). A shorter interval sends more for no use.
- On a small machine, lower `keep` (for example `"1h"`): the memory of the readings waiting
  goes down in proportion.
- Run `show` after each change of the settings, to see what leaves.
