# nodus-metrics

Supervision of NodusRetis (B2): the state of our servers, of the servers of volunteer
operators, and the voluntary reports of B2 users. Private dashboards for the team, a public
page and open data for everyone.

French version: [`README.fr.md`](README.fr.md).

## Parts

| Part | Where | What it does |
| --- | --- | --- |
| `nodus-metrics-agent` | next to a relay, a Blossom server or a B2 node | Reads `/metrics`, keeps only a closed list, sends it to the supervision. Opens no port. |
| Private supervision | `deploy/private/` | Receiver (one token per sender), storage (VictoriaMetrics), alerts (Slack), Grafana. |
| Public page | `deploy/public/` | Public totals only, a public Grafana page, the open data files (CSV, CC-BY-4.0). |
| `nodus-metrics-opendata` | in the public page | Writes the open data once a day. |
| `nodus-metrics-collector` | in the private supervision (profile `usage`) | Receives the voluntary B2 reports and keeps weekly totals only. |

All the programs are in one image, `ghcr.io/wvmscs/nodus-metrics`, for `linux/amd64` and
`linux/arm64`. The binaries alone: `docker buildx build --target binaries --output
type=local,dest=dist .`

## Guides

- Volunteer operators (relay or Blossom): [`docs/operators/guide.md`](docs/operators/guide.md)
  and the agreement [`docs/operators/agreement.md`](docs/operators/agreement.md).
- Private supervision: [`docs/admin/private.md`](docs/admin/private.md).
- Public page and open data: [`docs/admin/public.md`](docs/admin/public.md).
- Format of the B2 report: [`docs/usage-report.md`](docs/usage-report.md).

## What never leaves a server

- No IP address, no e-mail, no Nostr key, no user name: the agent refuses a series whose
  label looks like one, and keeps only the labels of its list.
- An operator appears under its name on the public page only if it chose so; otherwise it
  counts in the totals only.
- The B2 report has no identifier, carries random noise, and is published only when 20
  reports or more support a value.

## Development

See [`AGENTS.md`](AGENTS.md).

```sh
cargo test --workspace
python3 tools/dashboards.py          # writes the Grafana dashboards
```

Licence: GPL-3.0-or-later. Open data: CC-BY-4.0.
