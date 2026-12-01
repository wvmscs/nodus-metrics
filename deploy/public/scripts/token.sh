#!/bin/sh
# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Makes a new token for the private supervision, and prints it once. The old token stops
# working within 30 s. Put the new one in NM_PUBLIC_TOKEN of the private supervision.
# Run it in the folder of compose.yaml.
set -eu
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
echo "$token"
