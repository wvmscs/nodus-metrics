#!/bin/sh
# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Prepares the data folders, then runs the program under the account of the image
# (uid 10001). Started as root, it gives /data and /srv to that account (only the files
# that are not yet its own); started under another account, it runs the program as is.
set -e
if [ "$(id -u)" = 0 ]; then
    for d in /data /srv; do
        if [ -d "$d" ]; then
            find "$d" -xdev \( ! -user 10001 -o ! -group 10001 \) -exec chown -h 10001:10001 {} +
        fi
    done
    exec setpriv --reuid=10001 --regid=10001 --clear-groups -- "$@"
fi
exec "$@"
