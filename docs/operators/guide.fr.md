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

Résultat attendu : `show` affiche les séries qui partent ; le journal dit `started`, sans
`not read` ni `sending failed`.
