# Public page and open data: install

French version: [`public.fr.md`](public.fr.md).

For a separate machine, open to the Internet through an HTTPS proxy on another machine. It
holds only the `public:` series that the private supervision sends.

## Files

`<version>`: the version of the newest pre-release `nodus-metrics-<version>` (e.g. `0.2.0`) in
the [releases of nodusretis-org](https://github.com/wvmscs/nodusretis-org/releases). In
`.env`, set `NM_VERSION=<version>`: the image and the files are then of the same version.

```sh
mkdir public && cd public
curl -fsSL https://github.com/wvmscs/nodusretis-org/releases/download/nodus-metrics-<version>/deploy.tar.gz | tar xz --strip-components=2 deploy/public
cp env.example .env
```

Result:

```
public/
├── compose.yaml
├── .env                          versions, ports, Grafana password
├── vmauth/auth.yml               token of the private supervision (scripts/token.sh)
├── victoriametrics/keep-public.yml   keeps only the public: series
├── opendata/datasets.toml        files of the open data, licence
├── grafana/                      data source and public dashboard
└── data/                         storage and open data files
```

## Settings

- `.env`: `NM_GRAFANA_PASSWORD`, `NM_INTERNAL_KEY`, `NM_GRAFANA_URL`, the ports
  (`NM_RECEIVER_PORTS`, `NM_GRAFANA_PORTS`, `NM_OPENDATA_PORTS`). Each line is commented.
- `scripts/token.sh` prints a new token. Put it in `NM_PUBLIC_TOKEN` of the
  private supervision, with `NM_PUBLIC_URL`.
- `opendata/datasets.toml`: the datasets and their columns; read again before each
  writing.

## Start

```sh
docker compose up -d
```

Result: Grafana shows « NodusRetis: state of the network » without an account. After the
first day, `NM_OPENDATA_PORTS` serves `datapackage.json`, `LICENCE.txt` and one folder per
dataset (`<YYYY>/<YYYY-MM-DD>.csv`, `daily.csv`, `archives/<YYYY-MM>.tar.gz`).

One day again: `docker compose exec opendata nodus-metrics-opendata day <YYYY-MM-DD> --config /etc/nm/opendata/datasets.toml`.

Update: `docker compose pull && docker compose up -d`.
