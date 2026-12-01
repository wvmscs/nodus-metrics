# Guide: the agent next to a relay or a Blossom server

French version: [`guide.fr.md`](guide.fr.md).

1. Read and return the [agreement](agreement.md). You receive a token and an address.
2. Servers installed with `servers/compose.yaml` of nodusretis-org: follow « Supervision
   agent » in [its README](https://github.com/wvmscs/nodusretis-org/blob/main/servers/README.md).
3. Other installations: [`deploy/agent/compose.yaml`](../../deploy/agent/compose.yaml)
   joins the Docker network of your servers (`NM_JOIN_NETWORK`); the binary
   `nodus-metrics-agent` also runs alone:

   ```sh
   NODUS_METRICS_TOKEN=<token> nodus-metrics-agent show --config agent.toml
   NODUS_METRICS_TOKEN=<token> nodus-metrics-agent run --config agent.toml
   ```

   Settings: [`agent.example.toml`](../../crates/nodus-metrics-agent/agent.example.toml).
   The relay gives its metrics with `RELAY_METRICS_LISTEN` (or `metrics_listen`), Blossom
   with `BLOSSOM2_METRICS_LISTEN`.

Expected result: `show` prints the series that leave; the log says `started`, with no
`not read` and no `sending failed`.
