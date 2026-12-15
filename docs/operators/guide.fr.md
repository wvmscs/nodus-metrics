# Mode d'emploi : l'agent à côté d'un relais ou d'un serveur Blossom

Version anglaise de référence : [`guide.md`](guide.md).

1. Lisez et renvoyez l'[accord](agreement.fr.md). Vous recevez un jeton et une adresse.
2. Serveurs installés avec `servers/compose.yaml` de nodusretis-org : suivez « Agent de
   supervision » dans [son README](https://github.com/wvmscs/nodusretis-org/blob/main/servers/README.fr.md).
3. Autres installations : [`deploy/agent/compose.yaml`](../../deploy/agent/compose.yaml)
   rejoint le réseau Docker de vos serveurs (`NM_JOIN_NETWORK`) ; le binaire
   `nodus-metrics-agent` tourne aussi seul :

   ```sh
   NODUS_METRICS_TOKEN=<jeton> nodus-metrics-agent show --config agent.toml
   NODUS_METRICS_TOKEN=<jeton> nodus-metrics-agent run --config agent.toml
   ```

   Réglages : [`agent.example.toml`](../../crates/nodus-metrics-agent/agent.example.toml).
   Le relais donne ses métriques avec `RELAY_METRICS_LISTEN` (ou `metrics_listen`), Blossom
   avec `BLOSSOM2_METRICS_LISTEN`.

4. Le binaire en service utilisateur (`systemd --user`, sans root) :

   ```sh
   mkdir -p ~/nodus-metrics-agent ~/.config/nodus-metrics ~/.config/systemd/user
   # Décompressez nodus-metrics-linux-<arch>.tar.gz (pré-release nodus-metrics-<version> de
   # https://github.com/wvmscs/nodusretis-org/releases, vérifiée par SHA256SUMS.asc)
   # dans ~/nodus-metrics-agent/<version>/, puis :
   ln -sfn ~/nodus-metrics-agent/<version> ~/nodus-metrics-agent/current
   # Le jeton, lisible par vous seul :
   ( umask 077; printf 'NODUS_METRICS_TOKEN=%s\n' '<jeton>' >~/.config/nodus-metrics/agent.env )
   # Réglages : ~/.config/nodus-metrics/agent.toml, d'après agent.example.toml.
   ```

   L'unité : [`deploy/agent/nodus-metrics-agent.service`](../../deploy/agent/nodus-metrics-agent.service),
   aussi dans `deploy.tar.gz` de chaque release :

   ```sh
   cp nodus-metrics-agent.service ~/.config/systemd/user/
   systemctl --user daemon-reload
   systemctl --user enable --now nodus-metrics-agent
   journalctl --user -u nodus-metrics-agent
   ```

   Réglages faux ou jeton vide : l'agent s'arrête avec un message (code de sortie 1) et ne
   redémarre pas avant que vous les corrigiez et lanciez `systemctl --user restart
   nodus-metrics-agent`. Un changement de `agent.toml` s'applique tout de suite, sans
   redémarrage. Mise à jour : décompressez la nouvelle version, déplacez `current`,
   `systemctl --user restart nodus-metrics-agent`. Sans session ouverte du compte, le
   service tourne seulement si la persistance (« linger ») est activée pour ce compte
   (`loginctl enable-linger`, par l'administrateur du système).

Résultat attendu : `show` affiche les séries qui partent ; le journal dit `started`, sans
`not read` ni `sending failed`. La réception garde les lectures quand la base de la
supervision ne répond pas : un tel arrêt se voit dans la supervision, pas ici.

Une cible non lue (adresse qui ne répond pas, fichier absent, ou texte de plus de 16 Mio)
donne `up 0` pour cette cible, et le journal dit `not read: <raison>`, par exemple
`not read: more than 16777216 bytes`. Les autres cibles sont lues comme d'habitude.
