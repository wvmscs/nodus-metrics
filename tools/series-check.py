#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
"""Checks that every series read by a rule can reach the storage.

    python3 tools/series-check.py

A rule of deploy/private/rules/*.yml reads series by name. A series reaches the storage
only through a filter: the closed list of the agents (vmagent/receive-relabel.yml), the
« keep » of a job of vmagent/scrape.yml, or a recording rule. A rule that reads a series
dropped by every filter never fires, and the tests of the rules do not see it (they give
the series themselves). This check fails then, with the rule and the series.

The files are ours and simple: the check reads them with regular expressions (standard
library only, as tools/dashboards.py). It fails when it finds no rule or no filter.
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
PRIVATE = ROOT / "deploy/private"

# Jobs of vmagent/scrape.yml without a « keep »: the names they give, by their program.
# probe-http: the blackbox exporter, whose series all begin with probe_.
UNFILTERED_JOBS = {"probe-http": r"probe_.*"}

# PromQL words that are not series names.
WORDS = {"and", "or", "unless", "bool", "offset", "by", "without", "on", "ignoring",
         "group_left", "group_right", "inf", "nan"}


def keep_regexes():
    """Every « regex » of an « action: keep » on __name__, and of the unfiltered jobs."""
    found = []
    for path in (PRIVATE / "vmagent/receive-relabel.yml", PRIVATE / "vmagent/scrape.yml"):
        text = path.read_text()
        for m in re.finditer(r'regex:\s*"([^"]+)"\s*\n\s*action:\s*keep', text):
            found.append(m.group(1))
        for m in re.finditer(r'action:\s*keep\s*\n\s*source_labels:\s*\[__name__\]\s*\n'
                             r'\s*regex:\s*"([^"]+)"', text):
            found.append(m.group(1))
    jobs = re.findall(r"job_name:\s*(\S+)", (PRIVATE / "vmagent/scrape.yml").read_text())
    for job in jobs:
        if job in UNFILTERED_JOBS:
            found.append(UNFILTERED_JOBS[job])
    return [re.compile(r) for r in found]


def rules():
    """(file, name, expr) of every rule; and the names of the recording rules."""
    out, recorded = [], set()
    for path in sorted((PRIVATE / "rules").glob("*.yml")):
        lines = path.read_text().splitlines()
        name = None
        i = 0
        while i < len(lines):
            line = lines[i]
            m = re.match(r"\s*-\s*(alert|record):\s*(\S+)", line)
            if m:
                name = m.group(2)
                if m.group(1) == "record":
                    recorded.add(name)
            m = re.match(r"(\s*)expr:\s*(.*)$", line)
            if m:
                indent, expr = len(m.group(1)), m.group(2)
                if expr.strip() in ("|", ">", "|-", ">-"):
                    expr = ""
                    i += 1
                    while i < len(lines) and (not lines[i].strip()
                                              or len(lines[i]) - len(lines[i].lstrip()) > indent):
                        expr += " " + lines[i].strip()
                        i += 1
                    i -= 1
                out.append((path.name, name, expr))
            i += 1
    return out, recorded


def series_names(expr):
    """The series names of a PromQL expression."""
    expr = re.sub(r'"[^"]*"', "", expr)                      # strings
    expr = re.sub(r"\{[^}]*\}", "", expr)                     # label matchers
    expr = re.sub(r"\[[^\]]*\]", "", expr)                    # ranges
    expr = re.sub(r"\b(by|without|on|ignoring|group_left|group_right)\s*\([^)]*\)", "", expr)
    names = set()
    for m in re.finditer(r"[A-Za-z_:][A-Za-z0-9_:]*", expr):
        word = m.group(0)
        rest = expr[m.end():].lstrip()
        if rest.startswith("(") or word.lower() in WORDS:
            continue                                         # function or keyword
        if re.fullmatch(r"\d+[smhdwy]?", word) or m.start() > 0 and expr[m.start() - 1].isdigit():
            continue                                         # number such as 1e9
        names.add(word)
    return names


def main():
    regexes = keep_regexes()
    found, recorded = rules()
    if not regexes or not found:
        sys.exit("series-check: no filter or no rule found: the files changed shape")
    bad = []
    for file, name, expr in found:
        for series in sorted(series_names(expr)):
            if series in recorded or any(r.fullmatch(series) for r in regexes):
                continue
            bad.append(f"{file}: {name}: {series} is dropped before the storage")
    if bad:
        print("\n".join(bad))
        sys.exit(1)
    print(f"series-check: {len(found)} rules, every series reaches the storage")


if __name__ == "__main__":
    main()
