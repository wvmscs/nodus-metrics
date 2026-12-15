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

4. The binary as a user service (`systemd --user`, no root):

   ```sh
   mkdir -p ~/nodus-metrics-agent ~/.config/nodus-metrics ~/.config/systemd/user
   # Unpack nodus-metrics-linux-<arch>.tar.gz (pre-release nodus-metrics-<version> of
   # https://github.com/wvmscs/nodusretis-org/releases, checked with SHA256SUMS.asc) into
   # ~/nodus-metrics-agent/<version>/, then:
   ln -sfn ~/nodus-metrics-agent/<version> ~/nodus-metrics-agent/current
   # The token, readable by you only:
   ( umask 077; printf 'NODUS_METRICS_TOKEN=%s\n' '<token>' >~/.config/nodus-metrics/agent.env )
   # Settings: ~/.config/nodus-metrics/agent.toml, from agent.example.toml.
   ```

   The unit: [`deploy/agent/nodus-metrics-agent.service`](../../deploy/agent/nodus-metrics-agent.service),
   also in `deploy.tar.gz` of each release:

   ```sh
   cp nodus-metrics-agent.service ~/.config/systemd/user/
   systemctl --user daemon-reload
   systemctl --user enable --now nodus-metrics-agent
   journalctl --user -u nodus-metrics-agent
   ```

   Wrong settings or an empty token: the agent stops with a message (exit status 1) and is not
   started again until you correct them and run `systemctl --user restart
   nodus-metrics-agent`. A change of `agent.toml` is applied at once, without a restart.
   An update: unpack the new version, move `current`, `systemctl --user restart
   nodus-metrics-agent`. Without an open session of the account, the service runs only when
   lingering is on for that account (`loginctl enable-linger`, by the system administrator).

Expected result: `show` prints the series that leave; the log says `started`, with no
`not read` and no `sending failed`. The receiver keeps the readings while the storage of the
supervision does not answer: such a stop is seen by the supervision, not here.

A target that is not read (address that does not answer, file missing, or a text of more
than 16 MiB) gives `up 0` for that target, and the log says `not read: <reason>`, for
example `not read: more than 16777216 bytes`. The other targets are read as usual.
