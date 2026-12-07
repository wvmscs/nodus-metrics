#!/bin/sh
# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Tests the alerts (tests/rules/alerts.test.yml) with vmalert-tool unittest, at the
# version of VictoriaMetrics that the compose files use. Needs no supervision.
#
# vmalert-tool comes from VMALERT_TOOL when it is set, else from the release of
# VictoriaMetrics (Linux amd64), checked against its SHA-256 and kept in
# target/vmalert-tool/.
set -eu
version=v1.157.0
sum=f797ecaa5045a8f8095a813a3b3e2ef697e4086affcc174547cf559768044862
root=$(cd "$(dirname "$0")/.." && pwd)
grep -q "NM_VM_VERSION:-$version}" "$root/deploy/private/compose.yaml" || {
    echo "rules-test.sh: change version and sum to the VictoriaMetrics of compose.yaml" >&2
    exit 1
}
tool=${VMALERT_TOOL:-}
if [ -z "$tool" ]; then
    dir="$root/target/vmalert-tool/$version"
    tool="$dir/vmalert-tool-prod"
    if [ ! -x "$tool" ]; then
        mkdir -p "$dir"
        archive="$dir/vmutils.tar.gz"
        curl -fsSL -o "$archive" \
            "https://github.com/VictoriaMetrics/VictoriaMetrics/releases/download/$version/vmutils-linux-amd64-$version.tar.gz"
        echo "$sum  $archive" | sha256sum -c - >/dev/null
        tar -C "$dir" -xzf "$archive" vmalert-tool-prod
        rm -f "$archive"
    fi
fi
# The tests stay out of deploy/private/rules/: vmalert reads every *.yml there and stops
# on a file of tests (« unknown fields in config: rule_files, evaluation_interval, tests »).
cd "$root/tests/rules"
"$tool" unittest --files alerts.test.yml
