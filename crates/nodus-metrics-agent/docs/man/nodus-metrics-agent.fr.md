<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->
<!-- translation of en: 1e0755314017 -->

# nodus-metrics-agent - envoie les métriques d'un serveur à la supervision de NodusRetis

## SYNOPSIS

`nodus-metrics-agent` *commande* [`--config` *fichier*]

## DESCRIPTION

L'agent lit les points `/metrics` donnés dans son fichier de réglages, garde seulement les
métriques d'une liste fermée, retire les autres étiquettes, refuse toute série qui
ressemble à une adresse ou à une clé, et envoie le reste à la supervision. Il n'ouvre aucun
port et n'écrit rien sur le disque.

## COMMANDES

- `run`: Lit toutes les `interval` et envoie, sans fin. Le fichier de réglages est relu quand il change. Un fichier faux est refusé et l'agent garde ses réglages.
- `show`: Lit une fois et affiche exactement ce qui serait envoyé, une série par ligne. N'envoie rien.
- `lists [nom]`: Affiche les noms des listes intégrées, ou la liste *nom*.
- `relabel`: Affiche la règle que la réception de la supervision utilise pour garder seulement les métriques des listes intégrées.

## OPTIONS

- `--config` *fichier*: Fichier de réglages, pour `run` et `show`. Forme courte `-c`. Par défaut : `NODUS_METRICS_CONFIG`, sinon `agent.toml`.

## FICHIER DE RÉGLAGES

- `instance`: Le nom de ce serveur dans la supervision.
- `interval`: Temps entre deux lectures. `30s` par défaut, `5s` au moins.
- `keep`: Durée d'attente des lectures quand la supervision ne répond pas. `6h` par défaut.
- `[send] url`: L'adresse de la supervision.
- `[send] proxy`: Un proxy SOCKS facultatif, par exemple `socks5h://127.0.0.1:9050`.
- `[send] timeout`: La limite de temps d'un envoi. `20s` par défaut.
- `[[target]] job`: Le nom d'un point à lire.
- `[[target]] url`: Son adresse : `http://…`, `https://…`, `unix:/chemin`, ou `file:/chemin` (un fichier au format texte qu'un autre programme écrit ; chemin absolu, sans jeton). Plus de 16 Mio : pas lu.
- `[[target]] list`: Sa liste : un nom intégré, ou le chemin d'une liste TOML.
- `[[target]] token_env`: Le nom d'une variable d'environnement qui contient un jeton pour lire ce point. Facultatif.
- `[[target_file]] job`: Le nom des cibles d'un fichier qu'un autre programme écrit.
- `[[target_file]] path`: Le fichier, au format `file_sd` de Prometheus. Relu à chaque lecture. Absent : aucune cible.
- `[[target_file]] list`: La liste de ces cibles.
- `[[target_file]] labels`: Les étiquettes du fichier qui partent, par exemple `session`. L'adresse d'une cible ne part jamais.
- `[[target_file]] token_env`: Comme pour `[[target]]`.

## ENVIRONNEMENT

- `NODUS_METRICS_TOKEN`: Le jeton de ce serveur. Jamais dans le fichier de réglages. `run` s'arrête s'il est vide.
- `NODUS_METRICS_CONFIG`: Le fichier de réglages, quand `--config` n'est pas donné.
- `NODUS_METRICS_LOG`: Niveau du journal. `info` par défaut.

## FICHIERS

- `agent.toml`: Les réglages. Exemple : `agent.example.toml`.

## EXEMPLES

Voir ce qui quitterait le serveur, puis les métriques du relais qui peuvent partir :

```sh
nodus-metrics-agent show --config agent.toml
nodus-metrics-agent lists relay
```

## VOIR AUSSI

Le `README.fr.md` de l'agent (section « Exploitation ») et `docs/operators/guide.fr.md` de
nodus-metrics.
