# Supervision privée : installation

Version anglaise de référence : [`private.md`](private.md).

Pour la machine de la supervision privée (Docker rootless suffit). Le proxy HTTPS est sur
une autre machine.

## Fichiers

`<version>` : la version de la plus récente pré-release (par exemple `0.2.0`)
`nodus-metrics-<version>` dans les [releases de nodusretis-org](https://github.com/wvmscs/nodusretis-org/releases).
Dans `.env`, mettez `NM_VERSION=<version>` : l'image et les fichiers sont alors de la même
version.

```sh
mkdir supervision && cd supervision
curl -fsSL https://github.com/wvmscs/nodusretis-org/releases/download/nodus-metrics-<version>/deploy.tar.gz | tar xz --strip-components=2 deploy/private
cp env.example .env
cp alertmanager/alertmanager.example.yml alertmanager/alertmanager.yml
```

Résultat :

```
supervision/
├── compose.yaml
├── .env                      versions, ports, mots de passe, flux public, collecteur
├── vmauth/auth.yml           expéditeurs et jetons (scripts/token.sh)
├── vmagent/                  liste fermée, sondes des services, flux public
├── probes/*.yml              adresses sondées de l'extérieur
├── rules/                    alertes, séries publiques
├── alertmanager/             alertmanager.yml, slack_webhook
├── grafana/                  source de données et tableaux de bord
└── data/                     données de chaque service
```

## Réglages

- `.env` : `NM_GRAFANA_PASSWORD`, `NM_INTERNAL_KEY`, les ports (`NM_RECEIVER_PORTS`,
  `NM_GRAFANA_PORTS`, ex. `[2001:db8::5]:8427:8427`). Chaque ligne est commentée.
- `alertmanager/slack_webhook` : l'adresse du webhook Slack, sur une ligne.
- `probes/*.yml` : une ligne par adresse à sonder (voir `probes/example.yml`).

## Démarrage

```sh
docker compose up -d                       # supervision
docker compose --profile public up -d      # avec le flux de la page publique
docker compose --profile usage up -d       # avec le collecteur des rapports B2
```

Résultat : `docker compose ps` montre chaque service `running`. Grafana répond sur
`NM_GRAFANA_PORTS`, avec 7 tableaux de bord dans le dossier « NodusRetis ».

## Expéditeurs

```sh
scripts/token.sh add relay001 nom      # affiche le jeton, une fois ; « total » : totaux seulement
scripts/token.sh remove relay001
scripts/token.sh list
```

Le changement s'applique tout de suite, sans redémarrage (le script envoie SIGHUP à vmauth). Le proxy renvoie
`https://<nom de la réception>/api/v1/write` vers `NM_RECEIVER_PORTS`.

## Collecteur des rapports B2

1. `.env` : `NM_COLLECTOR_SECRET`, `NM_COLLECTOR_RELAYS` (commentés dans `env.example`).
2. `docker compose run --rm --no-deps collector nodus-metrics-collector --show-key`
   affiche la clé (`npub…`) à mettre dans `B2_USAGE_COLLECTOR` de B2.
3. `docker compose --profile usage up -d`.

## Changements et mise à jour

- `vmauth/`, `vmagent/scrape.yml`, `probes/`, `rules/` : relus sous 30 s.
- `alertmanager.yml` : `docker compose kill -s HUP alertmanager`.
- `vmagent/receive-relabel.yml` : `docker compose kill -s HUP receiver`.
- Mise à jour, dans le dossier `supervision/` (les fichiers de la livraison sont réécrits ;
  vos fichiers ne sont pas dans l'archive : `.env`, `vmauth/auth.yml`,
  `alertmanager/alertmanager.yml`, `alertmanager/slack_webhook`, vos `probes/*.yml`) :

  Pour une nouvelle `<version>`, mettez d'abord aussi `NM_VERSION=<version>` dans `.env`.

  ```sh
  rm -rf rules
  curl -fsSL https://github.com/wvmscs/nodusretis-org/releases/download/nodus-metrics-<version>/deploy.tar.gz | tar xz --strip-components=2 deploy/private
  docker compose pull && docker compose up -d
  docker compose kill -s HUP receiver alertmanager
  ```

  Avec le collecteur : ajoutez `--profile usage` à `pull` et à `up -d`.

  La commande `kill -s HUP` fait relire ses nouveaux fichiers au récepteur et à Alertmanager :
  sans elle, un conteneur que `up -d` ne recrée pas garde les anciens.

  `rules/` appartient à la livraison : il est remplacé en entier, car vmalert lit tous les
  `rules/*.yml` et un fichier retiré de la livraison doit partir. Il n'y a pas de place
  pour vos propres règles : une modification faite dans `rules/` est perdue à la mise à
  jour suivante.

## Disque

- La base (`data/victoriametrics`) grandit avec le nombre de séries et `NM_RETENTION`
  (`.env`, `90d` par défaut) : une rétention plus courte prend moins de disque.
- Gardez au moins 20 % de son disque libre (conseil de VictoriaMetrics). Sous 100 Mo
  libres, la base passe en lecture seule ; ensuite elle peut s'arrêter. Les alertes
  `StorageDiskFillsUp` (plein sous 24 h au rythme actuel, quelle que soit la cause) et
  `StorageDiskBelow20Percent` préviennent avant.
- Tant que la base ne répond pas, la réception garde les lectures sur disque, jusqu'à
  1 Go (`data/receiver`), et les envoie ensuite : les agents ne voient aucune erreur.
- `docker compose ps` montre la base `unhealthy` quand elle ne répond pas.
- Après un arrêt sur disque plein, la base peut rester arrêtée jusqu'à
  `docker compose up -d`, même avec `restart: unless-stopped` : une relance qui échoue
  tout de suite (disque toujours plein) n'est pas retentée. Documentation de Docker,
  « Start containers automatically », Restart policy details : « A restart policy only
  takes effect after a container starts successfully … up for at least 10 seconds ».
  Libérez le disque, puis `docker compose up -d`. C'est pourquoi les alertes de disque
  ci-dessus comptent.
- vmauth, le récepteur et Alertmanager ont `restart: always`. `docker compose kill -s HUP`
  (ci-dessus) marque un conteneur comme arrêté à la main. Avec `restart: unless-stopped`,
  Docker ne le relancerait pas au démarrage de la machine. Avec `restart: always`, un
  conteneur que vous arrêtez à la main repart aussi au démarrage de la machine.
