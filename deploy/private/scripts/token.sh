#!/bin/sh
# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Adds or removes a sender of the private supervision.
#   scripts/token.sh add <operator> <nom|total>   prints the new token, once
#   scripts/token.sh remove <operator>            the token stops working at once
#   scripts/token.sh list
# <operator>: lower-case letters, digits and "-". Run it in the folder of compose.yaml.
set -eu
# No restart: vmauth reads vmauth/auth.yml again (reload below). The file holds the tokens:
# it stays on this machine, readable by its owner only.
# vmauth reads its file again at once on SIGHUP (VictoriaMetrics docs, vmauth.md, « Config
# reload »); without Docker at hand, it reads it within 30 s (-configCheckInterval).
reload() {
  docker compose kill -s HUP vmauth >/dev/null 2>&1 \
    || echo "vmauth not reached: the change applies within 30 s" >&2
}
AUTH=vmauth/auth.yml
[ -f "$AUTH" ] || printf 'users:\n' >"$AUTH"
chmod 600 "$AUTH"

case "${1:-}" in
add)
  name=${2:?operator}
  shown=${3:?nom or total}
  printf '%s' "$name" | grep -Eq '^[a-z0-9][a-z0-9-]{0,40}$' || { echo "bad name: $name" >&2; exit 1; }
  case "$shown" in nom|total) ;; *) echo "nom or total" >&2; exit 1 ;; esac
  if grep -qx "  - name: $name" "$AUTH"; then echo "$name exists" >&2; exit 1; fi
  token=$(od -An -tx1 -N32 /dev/urandom | tr -d ' \n')
  cat >>"$AUTH" <<BLOCK
  - name: $name
    bearer_token: "$token"
    url_map:
      - src_paths: ["/api/v1/write"]
        url_prefix: "http://receiver:8429?extra_label=exploitant=$name&extra_label=publier=$shown"
BLOCK
  reload
  echo "$token"
  ;;
remove)
  name=${2:?operator}
  tmp=$(mktemp)
  awk -v n="  - name: $name" '
    $0 == n { skip = 1; next }
    skip && /^  - name: / { skip = 0 }
    !skip { print }' "$AUTH" >"$tmp" && cat "$tmp" >"$AUTH" && rm -f "$tmp"
  reload
  echo "removed: $name"
  ;;
list)
  grep -E '^  - name: ' "$AUTH" | sed 's/^  - name: //'
  ;;
*)
  sed -n '4,8p' "$0"
  exit 1
  ;;
esac
