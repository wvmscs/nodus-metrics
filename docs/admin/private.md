# Private supervision: install

French version: [`private.fr.md`](private.fr.md).

For the machine of the private supervision (Docker rootless is enough). The HTTPS proxy is
on another machine.

## Files

`<version>`: the version of the newest pre-release `nodus-metrics-<version>` (e.g. `0.2.0`) in
the [releases of nodusretis-org](https://github.com/wvmscs/nodusretis-org/releases). In
`.env`, set `NM_VERSION=<version>`: the image and the files are then of the same version.

```sh
mkdir supervision && cd supervision
curl -fsSL https://github.com/wvmscs/nodusretis-org/releases/download/nodus-metrics-<version>/deploy.tar.gz | tar xz --strip-components=2 deploy/private
cp env.example .env
cp alertmanager/alertmanager.example.yml alertmanager/alertmanager.yml
```

Result:

```
supervision/
├── compose.yaml
├── .env                      versions, ports, passwords, public feed, collector
├── vmauth/auth.yml           senders and tokens (scripts/token.sh)
├── vmagent/                  closed list, probes of the services, public feed
├── probes/*.yml              addresses probed from outside
├── rules/                    alerts, public series
├── alertmanager/             alertmanager.yml, slack_webhook
├── grafana/                  data source and dashboards
└── data/                     data of each service
```

## Settings

- `.env`: `NM_GRAFANA_PASSWORD`, `NM_INTERNAL_KEY`, the ports (`NM_RECEIVER_PORTS`,
  `NM_GRAFANA_PORTS`, e.g. `[2001:db8::5]:8427:8427`). Each line is commented.
- `alertmanager/slack_webhook`: the address of the Slack webhook, one line.
- `probes/*.yml`: one line per address to probe (see `probes/example.yml`).

## Start

```sh
docker compose up -d                       # supervision
docker compose --profile public up -d      # with the feed of the public page
docker compose --profile usage up -d       # with the collector of the B2 reports
```

Result: `docker compose ps` shows every service `running`. Grafana answers on
`NM_GRAFANA_PORTS`, with 7 dashboards in the folder « NodusRetis ».

## Senders

```sh
scripts/token.sh add relay001 nom      # prints the token, once; « total »: totals only
scripts/token.sh remove relay001
scripts/token.sh list
```

The change applies at once, without a restart (the script sends SIGHUP to vmauth). The proxy forwards
`https://<receiver name>/api/v1/write` to `NM_RECEIVER_PORTS`.

## Collector of the B2 reports

1. `.env`: `NM_COLLECTOR_SECRET`, `NM_COLLECTOR_RELAYS` (commented in `env.example`).
2. `docker compose run --rm --no-deps collector nodus-metrics-collector --show-key`
   prints the key (`npub…`) to put in `B2_USAGE_COLLECTOR` of B2.
3. `docker compose --profile usage up -d`.

## Changes and update

- `vmauth/`, `vmagent/scrape.yml`, `probes/`, `rules/`: read again within 30 s.
- `alertmanager.yml`: `docker compose kill -s HUP alertmanager`.
- `vmagent/receive-relabel.yml`: `docker compose kill -s HUP receiver`.
- Update, in the folder `supervision/` (the files of the release are written again; your
  files are not in the archive: `.env`, `vmauth/auth.yml`, `alertmanager/alertmanager.yml`,
  `alertmanager/slack_webhook`, your `probes/*.yml`):

  For a new `<version>`, also set `NM_VERSION=<version>` in `.env` first.

  ```sh
  rm -rf rules
  curl -fsSL https://github.com/wvmscs/nodusretis-org/releases/download/nodus-metrics-<version>/deploy.tar.gz | tar xz --strip-components=2 deploy/private
  docker compose pull && docker compose up -d
  docker compose kill -s HUP receiver alertmanager
  ```

  With the collector: add `--profile usage` to both `pull` and `up -d`.

  The command `kill -s HUP` makes the receiver and Alertmanager read their new files: a
  container that `up -d` does not recreate keeps the old ones without it.

  `rules/` belongs to the release: it is replaced as a whole, because vmalert reads every
  `rules/*.yml` and a file removed from the release must go. There is no place for rules of
  your own: a change made in `rules/` is lost at the next update.

## Disk

- The storage (`data/victoriametrics`) grows with the number of series and
  `NM_RETENTION` (`.env`, default `90d`): a shorter retention takes less disk.
- Keep at least 20 % of its disk free (advice of VictoriaMetrics). Under 100 MB free,
  the storage turns read-only; then it can stop. The alerts `StorageDiskFillsUp` (full
  within 24 h at the present pace, whatever fills the disk) and
  `StorageDiskBelow20Percent` warn before.
- While the storage does not answer, the receiver keeps the readings on disk, up to
  1 GB (`data/receiver`), and sends them later: the agents see no error.
- `docker compose ps` shows the storage `unhealthy` when it does not answer.
- After a stop on a full disk, the storage can stay stopped until `docker compose up -d`,
  even with `restart: unless-stopped`: a restart that fails at once (disk still full) is
  not tried again. Docker documentation, « Start containers automatically », Restart
  policy details: « A restart policy only takes effect after a container starts
  successfully … up for at least 10 seconds ». Free the disk, then `docker compose up -d`.
  This is why the disk alerts above matter.
- vmauth, the receiver and Alertmanager have `restart: always`. `docker compose kill -s HUP`
  (above) marks a container as stopped by hand. With `restart: unless-stopped`, Docker
  would then not start it again when the machine starts. With `restart: always`, a
  container that you stop by hand also starts again when the machine starts.
