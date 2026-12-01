# nodus-metrics

Supervision de NodusRetis (B2) : l'état de nos serveurs, des serveurs des exploitants
volontaires, et les rapports volontaires des utilisateurs de B2. Des tableaux de bord
privés pour l'équipe, une page publique et des données ouvertes pour tous.

Version anglaise de référence : [`README.md`](README.md).

## Parties

| Partie | Où | Rôle |
| --- | --- | --- |
| `nodus-metrics-agent` | à côté d'un relais, d'un serveur Blossom ou d'un nœud B2 | Lit `/metrics`, garde seulement une liste fermée, l'envoie à la supervision. N'ouvre aucun port. |
| Supervision privée | `deploy/private/` | Réception (un jeton par expéditeur), stockage (VictoriaMetrics), alertes (Slack), Grafana. |
| Page publique | `deploy/public/` | Seulement des totaux publics, une page Grafana publique, les fichiers de données ouvertes (CSV, CC-BY-4.0). |
| `nodus-metrics-opendata` | dans la page publique | Écrit les données ouvertes une fois par jour. |
| `nodus-metrics-collector` | dans la supervision privée (profil `usage`) | Reçoit les rapports volontaires de B2 et ne garde que des totaux par semaine. |

Tous les programmes sont dans une image, `ghcr.io/wvmscs/nodus-metrics`, pour
`linux/amd64` et `linux/arm64`.

## Modes d'emploi

- Exploitants volontaires (relais ou Blossom) : [`docs/operators/guide.fr.md`](docs/operators/guide.fr.md)
  et l'accord [`docs/operators/agreement.fr.md`](docs/operators/agreement.fr.md).
- Supervision privée : [`docs/admin/private.fr.md`](docs/admin/private.fr.md).
- Page publique et données ouvertes : [`docs/admin/public.fr.md`](docs/admin/public.fr.md).
- Format du rapport B2 : [`docs/usage-report.fr.md`](docs/usage-report.fr.md).

## Ce qui ne quitte jamais un serveur

- Aucune adresse IP, aucun e-mail, aucune clé Nostr, aucun nom d'utilisateur : l'agent
  refuse une série dont une étiquette y ressemble, et ne garde que les étiquettes de sa
  liste.
- Un exploitant apparaît sous son nom sur la page publique seulement s'il l'a choisi ;
  sinon il compte seulement dans les totaux.
- Le rapport B2 n'a aucun identifiant, porte un bruit aléatoire, et n'est publié que si
  20 rapports au moins soutiennent une valeur.

Licence : GPL-3.0-or-later. Données ouvertes : CC-BY-4.0.
