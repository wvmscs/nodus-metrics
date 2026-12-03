# nodus-metrics-agent

Lit les points `/metrics` des services d'un serveur, garde seulement une liste fermée de
métriques, et les envoie à la supervision de NodusRetis (Prometheus remote write). Il
n'ouvre aucun port d'écoute.

Version anglaise de référence : [`README.md`](README.md). Installation :
[`docs/operators/guide.fr.md`](../../docs/operators/guide.fr.md).

## Commandes

| Commande | Rôle |
| --- | --- |
| `nodus-metrics-agent run --config agent.toml` | Lit et envoie, sans fin. |
| `nodus-metrics-agent show --config agent.toml` | Lit une fois et affiche exactement ce qui partirait. N'envoie rien. |
| `nodus-metrics-agent lists [nom]` | Affiche les noms des listes intégrées, ou une liste. |
| `nodus-metrics-agent relabel` | Affiche la règle de la réception, qui garde seulement les métriques des listes intégrées. |

Réglages : [`agent.example.toml`](agent.example.toml). Le jeton vient seulement de
l'environnement : `NODUS_METRICS_TOKEN`. Niveau du journal : `NODUS_METRICS_LOG`
(`info` par défaut).

## Exploitation

### Entrées

- Les cibles du fichier de réglages, et seulement elles : un `[[target]]` par point, avec
  une adresse `http://…`, `https://…` ou `unix:/chemin`. L'agent ne cherche jamais de
  cible.
- Chaque cible a une liste : une liste intégrée (`relay`, `blossom`, `b2`, `host`,
  `jupyterhub`, `b2-usage`) ou le chemin d'une liste de l'exploitant (TOML).
- Une cible est lue toutes les `interval` (30 s par défaut, 5 s au moins), avec une limite
  de temps égale à `interval` ou à 10 s, la plus courte des deux.
- Le fichier de réglages est relu quand il change. Un fichier faux est refusé et l'agent
  garde ses réglages.

### Données gardées et mises à jour

| Données | Où | Mise à jour |
| --- | --- | --- |
| Lectures pas encore envoyées | En mémoire seulement | À chaque lecture ; effacées une fois envoyées, ou après `keep` (6 h par défaut). |
| Réglages | Le fichier de réglages (lu seulement) | Par l'exploitant. |

L'agent n'écrit rien sur le disque. Un redémarrage perd les lectures pas encore envoyées.

### Métriques

L'agent n'ouvre aucun point. Il ajoute à ce qu'il envoie, pour chaque cible :

- `up{job,instance}` : 1 quand la cible a répondu, 0 sinon ;
- `nodus_metrics_agent_build_info{instance,version}` : 1.

La supervision les montre dans le tableau « The supervision itself ».

### Manuel

Ce README, `nodus-metrics-agent --help`, et la page man
[`docs/man/nodus-metrics-agent.fr.md`](docs/man/nodus-metrics-agent.fr.md).

### Gestion des données

- Rétention : en mémoire, jusqu'à l'envoi, ou `keep` au plus. Rien sur le disque.
- Purge : inutile. Les lectures plus vieilles que `keep` sont effacées, les plus anciennes
  d'abord.
- Dédoublonnage et compactage : les étiquettes hors de la liste sont retirées, puis les
  séries devenues identiques sont additionnées. Une série dont une étiquette ressemble à
  une adresse IP, un e-mail, une clé Nostr ou une valeur de 64 chiffres hexadécimaux est
  refusée.
- Formats : lit le format texte Prometheus ou OpenMetrics ; envoie en Prometheus remote
  write 1.0 (protobuf, snappy), 20 000 séries par requête au plus.

### Recommandations et estimations

Mesuré le 03/12/2026 (version release, Linux x86_64), avec une cible relais et une cible
Blossom : 455 séries lues, 94 envoyées par lecture.

| Ressource | Mesure | Pour des lectures toutes les 30 s |
| --- | --- | --- |
| Mémoire | 8,5 Mo quand la réception répond ; environ 0,13 Mo de plus par lecture en attente | 8,5 Mo ; jusqu'à environ 100 Mo après 6 h sans réception (`keep = "6h"`) |
| Processeur | Environ 3 ms par lecture | Moins de 0,1 % d'un cœur |
| Réseau | Environ 1,5 ko par envoi (compressé) | Environ 180 ko par heure, 4,5 Mo par jour, plus HTTPS |
| Disque | Aucun | Aucun |

- Gardez l'`interval` par défaut (30 s). Un intervalle plus court envoie plus, sans utilité.
- Sur une petite machine, baissez `keep` (par exemple `"1h"`) : la mémoire des lectures en
  attente baisse d'autant.
- Lancez `show` après chaque changement des réglages, pour voir ce qui part.
