<!--
SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Rapport volontaire d'un nœud B2, version 1

Ce document est le contrat entre un nœud B2 (nodus-retis) et `nodus-metrics-collector`.
La version de référence est en anglais : [`usage-report.md`](usage-report.md).

## Termes

| Terme | Sens |
| --- | --- |
| Rapport | Un message qu'un nœud envoie une fois par semaine, seulement si son utilisateur a activé le réglage. |
| Collecteur | Le programme qui reçoit les rapports et ne garde que des totaux par semaine. |
| Clé du collecteur | La clé publique Nostr du collecteur (`npub…`). Le nœud la lit dans ses réglages. |
| Rumeur | L'événement intérieur d'une enveloppe NIP-59. Il n'est pas signé. |
| Clé de sceau | Une nouvelle clé que le nœud fait pour un seul rapport, puis oublie. |
| Bruit | Un changement aléatoire d'une valeur, fait par le nœud avant l'envoi. |

## Règles pour le nœud

1. Le réglage est désactivé par défaut. L'utilisateur l'active. Panic le désactive.
2. Le nœud peut montrer le rapport de la semaine en cours, avant le bruit (dans B2 :
   `b2 usage-report`, outil MCP `b2_usage_report`).
3. Le nœud envoie au plus un rapport par semaine ISO, à un moment tiré au hasard. Le
   rapport décrit la semaine complète précédente (`week`). Une semaine incomplète n'est
   jamais envoyée.
4. Le rapport n'a aucun identifiant : ni empreinte, ni PeerId, ni pseudo, ni canal, ni
   geohash, ni adresse, ni heure précise.
5. Le nœud fait une nouvelle clé de sceau pour chaque rapport. Il n'utilise jamais sa
   propre identité.
6. Le nœud envoie le rapport par ses relais habituels (par défaut, ceux du projet). Quand
   Tor est activé, il passe par Tor, jamais en direct.
7. Si l'envoi échoue, le nœud réessaie plus tard dans la même semaine. Si la semaine se
   termine avant, le rapport est abandonné. Le nœud n'envoie jamais deux rapports pour une
   semaine.

## La rumeur

- `kind` : 9420.
- `pubkey` : la clé de sceau.
- `tags` : un seul tag `nonce` (NIP-13). La difficulté est de 20 bits, et le tag
  l'annonce : `["nonce", "<n>", "20"]`. L'identifiant de la rumeur a au moins 20 bits de
  tête à zéro.
- `created_at` : l'heure de l'envoi (NIP-59 la cache dans l'enveloppe).
- `content` : l'objet JSON ci-dessous, avec exactement ces champs.

| Champ | Valeurs | Bruit |
| --- | --- | --- |
| `v` | `1` | non |
| `week` | semaine ISO, `YYYY-Www` | non |
| `version` | version de B2, `majeure.mineure` (ex. `0.32`) | non |
| `platform` | `ios`, `android`, `macos`, `linux`, `windows`, `web`, `other` | oui |
| `tor` | `on`, `off` (le réglage) | oui |
| `ble` | `yes`, `no` (un lien Bluetooth a été ouvert cette semaine) | oui |
| `nostr` | `yes`, `no` (un relais Nostr a servi cette semaine) | oui |
| `direct` | `yes`, `no` (un lien direct a été ouvert cette semaine) | oui |
| `peers` | `0`, `1-5`, `6-20`, `21+` (le plus de pairs vus en même temps) | oui |
| `messages` | `0`, `1-10`, `11-100`, `101+` (messages envoyés cette semaine) | oui |
| `relays_reachable` | `0-25`, `26-50`, `51-75`, `76-100` (pourcentage des relais qui ont répondu) | oui |
| `energy` | `full`, `eco`, `auto` (le mode d'énergie le plus utilisé) | oui |

## Bruit

Pour chaque champ marqué « oui », indépendamment :

1. Tirer un nombre `r` dans [0, 1).
2. Si `r < 0,25`, remplacer la valeur par une valeur tirée uniformément parmi toutes les
   valeurs du champ (la vraie valeur peut sortir à nouveau).

Le collecteur corrige les totaux. Pour un champ à `k` valeurs, `n` rapports et `m`
rapports qui portent la valeur `x`, l'estimation est `(m − n × 0,25 / k) / 0,75`, gardée
entre 0 et `n`.

## L'enveloppe

Le nœud enveloppe la rumeur avec NIP-59 pour la clé du collecteur :

1. Sceau (kind 13) : la rumeur, chiffrée avec NIP-44 de la clé de sceau vers la clé du
   collecteur, signée avec la clé de sceau.
2. Enveloppe (kind 1059) : le sceau, chiffré avec NIP-44 d'une seconde clé aléatoire vers
   la clé du collecteur, avec le tag `["p", "<clé du collecteur>"]`, et un `created_at`
   reculé d'un temps aléatoire jusqu'à 2 jours (NIP-59).

## Ce que fait le collecteur

1. Il accepte un rapport seulement si chaque champ est dans son ensemble de valeurs, si la
   preuve de travail est atteinte, et si `week` est la semaine ISO en cours ou la
   précédente.
2. Il compte une enveloppe une seule fois, même si plusieurs relais la donnent.
3. Il ajoute le rapport aux totaux de sa semaine, puis oublie le rapport.
4. Il garde les totaux de trois semaines au plus.
5. Pour la dernière semaine complète, il donne une valeur seulement si elle vient d'au
   moins 20 rapports (décision D12). Une valeur sous 20 n'est jamais envoyée ni publiée.
