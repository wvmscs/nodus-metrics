<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# nodus-metrics-agent(1)

## NOM

nodus-metrics-agent - envoie les métriques d'un serveur à la supervision de NodusRetis

## SYNOPSIS

`nodus-metrics-agent run` [`--config` *fichier*]

`nodus-metrics-agent show` [`--config` *fichier*]

`nodus-metrics-agent lists` [*nom*]

`nodus-metrics-agent relabel`

## DESCRIPTION

L'agent lit les points `/metrics` donnés dans son fichier de réglages, garde seulement les
métriques d'une liste fermée, retire les autres étiquettes, refuse toute série qui
ressemble à une adresse ou à une clé, et envoie le reste à la supervision. Il n'ouvre aucun
port et n'écrit rien sur le disque.

## COMMANDES

`run`
: Lit toutes les `interval` et envoie, sans fin. Le fichier de réglages est relu quand il
  change ; un fichier faux est refusé et l'agent garde ses réglages.

`show`
: Lit une fois et affiche exactement ce qui serait envoyé, une série par ligne. N'envoie
  rien.

`lists` [*nom*]
: Affiche les noms des listes intégrées, ou la liste *nom*.

`relabel`
: Affiche la règle que la réception de la supervision utilise pour garder seulement les
  métriques des listes intégrées.

## OPTIONS

`-c`, `--config` *fichier*, `NODUS_METRICS_CONFIG`
: Le fichier de réglages. Par défaut : `agent.toml`.

## FICHIER DE RÉGLAGES

`instance`
: Le nom de ce serveur dans la supervision.

`interval`
: Temps entre deux lectures. `30s` par défaut, `5s` au moins.

`keep`
: Durée d'attente des lectures quand la supervision ne répond pas. `6h` par défaut.

`[send]` `url`, `proxy`, `timeout`
: L'adresse de la supervision ; un proxy SOCKS facultatif (`socks5h://…`) ; la limite de
  temps d'un envoi (`20s` par défaut).

`[[target]]` `job`, `url`, `list`
: Un point à lire (`http://…`, `https://…`, `unix:/chemin`), son nom, et sa liste (nom
  intégré ou chemin d'une liste TOML).

## ENVIRONNEMENT

`NODUS_METRICS_TOKEN`
: Le jeton de ce serveur. Jamais dans le fichier de réglages.

`NODUS_METRICS_LOG`
: Niveau du journal. `info` par défaut.

## FICHIERS

`agent.toml`
: Les réglages. Exemple : `agent.example.toml`.

## EXEMPLES

`NODUS_METRICS_TOKEN=… nodus-metrics-agent show --config agent.toml`
: Voir ce qui quitterait le serveur.

`nodus-metrics-agent lists relay`
: Voir les métriques du relais qui peuvent partir.

## VOIR AUSSI

`README.fr.md` de l'agent (section « Exploitation »), `docs/operators/guide.fr.md` de
nodus-metrics.
