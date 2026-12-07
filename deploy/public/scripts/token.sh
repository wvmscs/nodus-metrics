#!/bin/sh
# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Makes a new token for the private supervision, and prints it once. The old token stops
# working at once. Put the new one in NM_PUBLIC_TOKEN of the private supervision.
# Run it in the folder of compose.yaml.
set -eu
# vmauth reads its file again at once on SIGHUP (VictoriaMetrics docs, vmauth.md, « Config
# reload »); without Docker at hand, it reads it within 30 s (-configCheckInterval).
reload() {
  docker compose kill -s HUP vmauth >/dev/null 2>&1 \
    || echo "vmauth not reached: the change applies within 30 s" >&2
}
token=$(od -An -tx1 -N32 /dev/urandom | tr -d ' \n')
umask 077
cat >vmauth/auth.yml <<YAML
users:
  - name: private
    bearer_token: "$token"
    url_map:
      - src_paths: ["/api/v1/write"]
        url_prefix: "http://victoriametrics:8428"
YAML
reload
echo "$token"
