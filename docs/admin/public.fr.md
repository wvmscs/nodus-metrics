# Page publique et données ouvertes : installation

Version anglaise de référence : [`public.md`](public.md).

Pour une machine séparée, ouverte sur Internet par un proxy HTTPS sur une autre machine.
Elle ne contient que les séries `public:` que la supervision privée envoie.

## Fichiers

`<version>` : la version de la plus récente pré-release (par exemple `0.2.0`)
`nodus-metrics-<version>` dans les [releases de nodusretis-org](https://github.com/wvmscs/nodusretis-org/releases).
Dans `.env`, mettez `NM_VERSION=<version>` : l'image et les fichiers sont alors de la même
version.

```sh
mkdir public && cd public
curl -fsSL https://github.com/wvmscs/nodusretis-org/releases/download/nodus-metrics-<version>/deploy.tar.gz | tar xz --strip-components=2 deploy/public
cp env.example .env
```

Résultat :

```
public/
├── compose.yaml
├── .env                          versions, ports, mot de passe Grafana
├── vmauth/auth.yml               jeton de la supervision privée (scripts/token.sh)
├── victoriametrics/keep-public.yml   garde seulement les séries public:
├── opendata/datasets.toml        fichiers des données ouvertes, licence
├── grafana/                      source de données et tableau public
└── data/                         stockage et fichiers des données ouvertes
```

## Réglages

- `.env` : `NM_GRAFANA_PASSWORD`, `NM_INTERNAL_KEY`, `NM_GRAFANA_URL`, les ports
  (`NM_RECEIVER_PORTS`, `NM_GRAFANA_PORTS`, `NM_OPENDATA_PORTS`). Chaque ligne est commentée.
- `scripts/token.sh` affiche un nouveau jeton. Mettez-le dans `NM_PUBLIC_TOKEN` de
  la supervision privée, avec `NM_PUBLIC_URL`.
- `opendata/datasets.toml` : les jeux de données et leurs colonnes ; relu avant chaque
  écriture.

## Démarrage

```sh
docker compose up -d
```

Résultat : Grafana montre « NodusRetis: state of the network » sans compte. Après le
premier jour, `NM_OPENDATA_PORTS` sert `datapackage.json`, `LICENCE.txt` et un dossier par
jeu (`<YYYY>/<YYYY-MM-DD>.csv`, `daily.csv`, `archives/<YYYY-MM>.tar.gz`).

Réécrire un jour : `docker compose exec opendata nodus-metrics-opendata day <YYYY-MM-DD> --config /etc/nm/opendata/datasets.toml`.

Mise à jour : `docker compose pull && docker compose up -d`.
