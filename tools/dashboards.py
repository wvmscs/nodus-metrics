#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
"""Writes the Grafana dashboards of the private and public supervision.

    python3 tools/dashboards.py          # writes deploy/*/grafana/dashboards/*.json
    python3 tools/dashboards.py --check  # fails if a file is not up to date

The dashboards are code: change them here, never in Grafana.
"""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DS = {"type": "prometheus", "uid": "victoriametrics"}


class Board:
    def __init__(self, uid, title, variables=()):
        self.uid, self.title, self.panels = uid, title, []
        self.x = self.y = 0
        self.variables = list(variables)

    def _place(self, w, h):
        if self.x + w > 24:
            self.x, self.y = 0, self.y + h
        pos = {"x": self.x, "y": self.y, "w": w, "h": h}
        self.x += w
        return pos

    def row(self, title):
        if self.x:
            self.x, self.y = 0, self.y + 8
        self.panels.append({"type": "row", "title": title, "collapsed": False,
                            "gridPos": {"x": 0, "y": self.y, "w": 24, "h": 1}, "panels": []})
        self.y += 1

    def _targets(self, exprs):
        return [{"datasource": DS, "expr": e, "legendFormat": l, "refId": chr(65 + i)}
                for i, (e, l) in enumerate(exprs)]

    def graph(self, title, exprs, unit="short", w=12, stack=False):
        self.panels.append({
            "type": "timeseries", "title": title, "datasource": DS,
            "gridPos": self._place(w, 8), "targets": self._targets(exprs),
            "fieldConfig": {"defaults": {"unit": unit, "custom": {
                "fillOpacity": 10, "stacking": {"mode": "normal" if stack else "none"}}},
                "overrides": []},
            "options": {"legend": {"displayMode": "list", "placement": "bottom"},
                        "tooltip": {"mode": "multi"}},
        })

    def stat(self, title, expr, unit="short", w=4, legend="", thresholds=None):
        steps = thresholds or [{"color": "green", "value": None}]
        self.panels.append({
            "type": "stat", "title": title, "datasource": DS,
            "gridPos": self._place(w, 4), "targets": self._targets([(expr, legend)]),
            "fieldConfig": {"defaults": {"unit": unit, "thresholds": {
                "mode": "absolute", "steps": steps}}, "overrides": []},
            "options": {"reduceOptions": {"calcs": ["lastNotNull"]}, "colorMode": "value",
                        "graphMode": "area", "textMode": "auto"},
        })

    def table(self, title, expr, w=24, h=8, columns=None):
        self.panels.append({
            "type": "table", "title": title, "datasource": DS,
            "gridPos": self._place(w, h),
            "targets": [{"datasource": DS, "expr": expr, "format": "table", "instant": True,
                         "refId": "A"}],
            "transformations": [{"id": "organize", "options": {
                "excludeByName": {"Time": True, "__name__": True}, "renameByName": columns or {}}}],
            "fieldConfig": {"defaults": {}, "overrides": []},
        })
        self.x, self.y = 0, self.y + h

    def json(self):
        tmpl = []
        for name, query in self.variables:
            tmpl.append({"name": name, "type": "query", "datasource": DS, "query": {
                "query": query, "refId": name}, "includeAll": True, "multi": True,
                "current": {"text": "All", "value": "$__all"}, "refresh": 2, "sort": 1})
        return {"uid": self.uid, "title": self.title, "tags": ["nodusretis"],
                "schemaVersion": 39, "editable": False, "time": {"from": "now-24h", "to": "now"},
                "refresh": "1m", "timezone": "browser", "templating": {"list": tmpl},
                "panels": self.panels}


SEL = 'exploitant=~"$exploitant", instance=~"$instance"'
VARS = lambda metric: [("exploitant", f"label_values({metric}, exploitant)"),
                       ("instance", f'label_values({metric}{{exploitant=~"$exploitant"}}, instance)')]


def private():
    boards = []

    b = Board("nm-overview", "Overview")
    b.stat("Agents sending", "count(lag(nodus_metrics_agent_build_info[1d]) < 120)", w=6)
    b.stat("Targets not read", "count(up == 0) or vector(0)", w=6,
           thresholds=[{"color": "green", "value": None}, {"color": "red", "value": 1}])
    b.table("Agents: seconds since the last reading received",
            "time() - max by (exploitant, instance) (tlast_over_time(nodus_metrics_agent_build_info[1d]))",
            h=6, columns={"Value": "seconds"})
    b.stat("Probes failing", "count(probe_success == 0) or vector(0)", w=6,
           thresholds=[{"color": "green", "value": None}, {"color": "red", "value": 1}])
    b.stat("Alerts firing", 'count(ALERTS{alertstate="firing"}) or vector(0)', w=6,
           thresholds=[{"color": "green", "value": None}, {"color": "orange", "value": 1}])
    b.table("Services", 'max by (exploitant, instance, job) (up)',
            columns={"Value": "up (1 = read)"})
    b.table("Probes", 'max by (exploitant, instance) (probe_success)', h=6,
            columns={"Value": "answers (1 = yes)"})
    b.table("Certificates: days left",
            'max by (instance) ((probe_ssl_earliest_cert_expiry - time()) / 86400)', h=6,
            columns={"Value": "days"})
    b.table("Alerts firing", 'ALERTS{alertstate="firing"}', h=6)
    boards.append(b)

    b = Board("nm-relays", "Nostr relays", VARS("nostr_connections_open"))
    b.graph("Open connections", [(f"sum by (instance) (nostr_connections_open{{{SEL}}})", "{{instance}}")])
    b.graph("Open subscriptions", [(f"sum by (instance) (nostr_subscriptions_open{{{SEL}}})", "{{instance}}")])
    b.graph("Events received / s", [(f"sum by (instance) (rate(nostr_cmd_event_total{{{SEL}}}[5m]))", "{{instance}}")], "ops")
    b.graph("Events sent / s", [(f"sum by (instance) (rate(nostr_events_sent_total{{{SEL}}}[5m]))", "{{instance}}")], "ops")
    b.graph("Refused (rate-limited) / s", [(f"sum by (instance) (rate(nostr_events_rate_limited_total{{{SEL}}}[5m]))", "{{instance}}")], "ops")
    b.graph("Write queue (part of maximum)", [(f"max by (instance) (nostr_event_queue{{{SEL}}} / nostr_event_queue_max{{{SEL}}})", "{{instance}}")], "percentunit")
    b.graph("Query time, 95th percentile", [(f"histogram_quantile(0.95, sum by (instance, le) (rate(nostr_query_seconds_bucket{{{SEL}}}[5m])))", "{{instance}}")], "s")
    b.graph("Write time, 95th percentile", [(f"histogram_quantile(0.95, sum by (instance, le) (rate(nostr_events_write_seconds_bucket{{{SEL}}}[5m])))", "{{instance}}")], "s")
    b.graph("Database size", [(f"max by (instance) (nostr_db_bytes{{{SEL}}})", "{{instance}}")], "bytes")
    b.graph("NIP-29 groups", [(f"max by (instance) (nostr_nip29_groups{{{SEL}}})", "{{instance}}")])
    b.graph("Disconnections / s, by reason", [(f"sum by (reason) (rate(nostr_disconnects_total{{{SEL}}}[5m]))", "{{reason}}")], "ops")
    b.table("Versions", f"max by (instance, version, commit) (nostr_relay_build_info{{{SEL}}})", h=6)
    boards.append(b)

    b = Board("nm-blossom", "Blossom servers", VARS("blossom2_bytes_used"))
    b.graph("Space used", [(f"max by (instance) (blossom2_bytes_used{{{SEL}}})", "{{instance}} used"),
                           (f"max by (instance) (blossom2_bytes_max{{{SEL}}} > 0)", "{{instance}} maximum")], "bytes")
    b.graph("Files", [(f"max by (instance) (blossom2_blobs{{{SEL}}})", "{{instance}}")])
    b.graph("Uploads and downloads / s", [
        (f"sum by (instance) (rate(blossom2_uploads_total{{{SEL}}}[5m]))", "{{instance}} uploads"),
        (f"sum by (instance) (rate(blossom2_downloads_total{{{SEL}}}[5m]))", "{{instance}} downloads")], "ops")
    b.graph("Bytes received / s", [(f"sum by (instance) (rate(blossom2_uploaded_bytes_total{{{SEL}}}[5m]))", "{{instance}}")], "Bps")
    b.graph("Refused / s, by reason", [(f"sum by (reason) (rate(blossom2_refusals_total{{{SEL}}}[5m]))", "{{reason}}")], "ops")
    b.graph("Request time, 95th percentile", [(f"histogram_quantile(0.95, sum by (instance, le) (rate(blossom2_request_seconds_bucket{{{SEL}}}[5m])))", "{{instance}}")], "s")
    b.graph("Ready (1 = yes)", [(f"min by (instance, part) (blossom2_ready{{{SEL}}})", "{{instance}} {{part}}")])
    b.graph("Blocked keys and quarantine", [
        (f"max by (instance) (blossom2_blocked_keys{{{SEL}}})", "{{instance}} blocked keys"),
        (f"max by (instance) (blossom2_quarantined{{{SEL}}})", "{{instance}} quarantine")])
    b.table("Versions", f"max by (instance, version, commit) (blossom2_build_info{{{SEL}}})", h=6)
    boards.append(b)

    b = Board("nm-b2", "B2 nodes", VARS("b2_uptime_seconds"))
    b.graph("Peers", [(f"max by (instance) (b2_peers{{{SEL}}})", "{{instance}}")])
    b.graph("Open links, by transport", [(f"sum by (transport) (b2_links{{{SEL}}})", "{{transport}}")], stack=True)
    b.graph("Mesh packets / s, by event", [(f"sum by (event) (rate(b2_mesh_packets_total{{{SEL}}}[5m]))", "{{event}}")], "ops")
    b.graph("Mesh drops / s, by reason", [(f"sum by (reason) (rate(b2_mesh_dropped_total{{{SEL}}}[5m]))", "{{reason}}")], "ops")
    b.graph("Relay events confirmed and lost / s", [
        (f"sum by (instance) (rate(b2_relay_events_confirmed_total{{{SEL}}}[5m]))", "{{instance}} confirmed"),
        (f"sum by (instance) (rate(b2_relay_events_lost_total{{{SEL}}}[5m]))", "{{instance}} lost")], "ops")
    b.graph("Relays, by state", [(f"sum by (state) (b2_relays{{{SEL}}})", "{{state}}")], stack=True)
    b.graph("Internet link", [(f"max by (instance, state) (b2_internet_state{{{SEL}}})", "{{instance}} {{state}}")])
    b.graph("Stored packets", [(f"max by (instance) (b2_stored_packets{{{SEL}}})", "{{instance}}")])
    b.table("Versions and uptime", f"max by (instance, version) (b2_build_info{{{SEL}}}) * on (instance) group_left max by (instance) (b2_uptime_seconds{{{SEL}}})",
            h=6, columns={"Value": "uptime (s)"})
    boards.append(b)

    # The demonstration: the hub, and the B2 node of each visit (job demo-instance, one
    # label `session` per visit, drawn at random by the hub).
    v = 'job="demo-instance", session=~"$session"'
    b = Board("nm-demo", "Public demonstration",
              [("session", 'label_values(up{job="demo-instance"}, session)')])
    b.stat("Visits in the period", 'count(count by (session) (count_over_time(up{job="demo-instance"}[$__range]))) or vector(0)', w=6)
    b.stat("Running instances", "sum(jupyterhub_running_servers) or vector(0)", w=6)
    b.stat("Starts refused or failed (period)", 'sum(increase(jupyterhub_server_spawn_duration_seconds_count{status!="success"}[$__range])) or vector(0)', w=6,
           thresholds=[{"color": "green", "value": None}, {"color": "red", "value": 1}])
    b.table("Readings by visit (one every 15 s)", f"count_over_time(up{{{v}}}[$__range])",
            h=8, columns={"Value": "readings"})
    b.row("Path of the visits")
    b.graph("Peers seen, by visit", [(f"max by (session) (b2_peers{{{v}}})", "{{session}}")])
    b.graph("Relays reachable, by visit", [(f'sum by (session) (b2_relays{{state="connected", {v}}})', "{{session}}")])
    b.graph("Packets / min, by visit and event", [(f"sum by (session, event) (increase(b2_mesh_packets_total{{{v}}}[1m]))", "{{session}} {{event}}")])
    b.graph("Events confirmed by the relays / min, by visit", [(f"sum by (session) (increase(b2_relay_events_confirmed_total{{{v}}}[1m]))", "{{session}}")])
    b.row("Hub")
    b.graph("Running instances", [("sum(jupyterhub_running_servers)", "instances")])
    b.graph("Active users, by period", [("max by (period) (jupyterhub_active_users)", "{{period}}")])
    b.graph("Start time, 95th percentile", [("histogram_quantile(0.95, sum by (le) (rate(jupyterhub_server_spawn_duration_seconds_bucket[1h])))", "start")], "s")
    b.graph("Starts / h, by result", [("sum by (status) (increase(jupyterhub_server_spawn_duration_seconds_count[1h]))", "{{status}}")])
    boards.append(b)

    # The service of the recommended relay lists (geo-lists): it runs once a day and writes
    # its state to a file that the agent reads (list "geo-lists").
    red0 = [{"color": "red", "value": None}, {"color": "green", "value": 1}]
    b = Board("nm-geo-lists", "Lists service (geo-lists)", VARS("geo_lists_build_info"))
    b.stat("Last run", f"time() - max(geo_lists_last_run_timestamp_seconds{{{SEL}}})", "s", w=6)
    b.stat("Last publication", f"time() - max(geo_lists_last_success_timestamp_seconds{{{SEL}}})", "s", w=6,
           thresholds=[{"color": "green", "value": None}, {"color": "red", "value": 26 * 3600}])
    b.stat("Last run without error (1 = yes)", f"min(geo_lists_last_run_ok{{{SEL}}})", w=6, thresholds=red0)
    b.stat("Checks passed (1 = all)", f"min(geo_lists_check_ok{{{SEL}}})", w=6, thresholds=red0)
    b.row("Relays")
    for state, title in (("usable", "Usable"), ("refused", "Refused"),
                         ("unknown", "No answer"), ("untested", "Not yet tested")):
        b.stat(title, f'sum(geo_lists_union_relays{{state="{state}", {SEL}}})', w=6)
    b.graph("Relays, by last verdict", [(f"sum by (state) (geo_lists_union_relays{{{SEL}}})", "{{state}}")], stack=True)
    b.graph("Relays by source: received, published, removed", [
        (f"sum by (source) (geo_lists_source_relays{{{SEL}}})", "{{source}} received"),
        (f"sum by (source) (geo_lists_published_relays{{{SEL}}})", "{{source}} published"),
        (f"sum by (source) (geo_lists_removed_relays{{{SEL}}})", "{{source}} removed")])
    b.graph("Relays that took the signed lists", [
        (f"sum(geo_lists_relays_accepted{{{SEL}}})", "accepted"),
        (f"sum(geo_lists_relays_total{{{SEL}}})", "given")])
    b.row("Retention measured")
    b.stat("Relays measured", f"sum(geo_lists_retention_relays{{{SEL}}})", w=12)
    b.stat("Witness events still in measurement", f"sum(geo_lists_retention_witnesses{{{SEL}}})", w=12)
    b.table("Relays by class of event: retention known, and retention 0 (keep nothing)",
            f'label_replace(sum by (class) (geo_lists_retention_known{{{SEL}}}), "count", "known", "", "")'
            f' or label_replace(sum by (class) (geo_lists_retention_zero{{{SEL}}}), "count", "zero", "", "")',
            h=6, columns={"Value": "relays"})
    b.row("Checks and versions")
    b.table("Checks before each run (1 = passed)", f"min by (instance, check) (geo_lists_check_ok{{{SEL}}})",
            h=6, columns={"Value": "passed"})
    b.table("Versions", f"max by (instance, version, commit) (geo_lists_build_info{{{SEL}}})", h=4)
    boards.append(b)

    b = Board("nm-hosts", "Machines", VARS("node_load1"))
    b.graph("Free disk (part)", [(f"min by (instance, mountpoint) (node_filesystem_avail_bytes{{{SEL}}} / node_filesystem_size_bytes{{{SEL}}})", "{{instance}} {{mountpoint}}")], "percentunit")
    b.graph("Free memory (part)", [(f"max by (instance) (node_memory_MemAvailable_bytes{{{SEL}}} / node_memory_MemTotal_bytes{{{SEL}}})", "{{instance}}")], "percentunit")
    b.graph("Load (1 min)", [(f"max by (instance) (node_load1{{{SEL}}})", "{{instance}}")])
    b.graph("Processor busy (part)", [(f'1 - avg by (instance) (rate(node_cpu_seconds_total{{mode="idle", {SEL}}}[5m]))', "{{instance}}")], "percentunit")
    boards.append(b)

    b = Board("nm-supervision", "The supervision itself")
    b.graph("Series received / s", [("sum(rate(vm_rows_inserted_total[5m]))", "rows")], "ops")
    b.graph("Free disk of the storage", [("min(vm_free_disk_space_bytes)", "free")], "bytes")
    b.graph("Storage size", [("sum(vm_data_size_bytes)", "data")], "bytes")
    b.graph("Notifications that failed / s", [("sum(rate(alertmanager_notifications_failed_total[5m]))", "failed")], "ops")
    boards.append(b)
    return boards


def public():
    b = Board("nm-public", "NodusRetis: state of the network")
    b.stat("Relays in service", 'public:services_up:total{job="relay"}', w=6)
    b.stat("Blossom servers in service", 'public:services_up:total{job="blossom"}', w=6)
    b.stat("Open connections (all relays)", "public:relay_connections_open:total", w=6)
    b.stat("Blossom: stored files", "public:blossom_blobs:total", w=6)
    b.table("Servers", "public:service_up", columns={"exploitant": "operator", "Value": "in service (1 = yes)"})
    b.graph("Events received / s", [("public:relay_events_received:rate5m:total", "all relays"),
                                    ("public:relay_events_received:rate5m", "{{exploitant}}")], "ops")
    b.graph("Events sent / s", [("public:relay_events_sent:rate5m:total", "all relays"),
                                ("public:relay_events_sent:rate5m", "{{exploitant}}")], "ops")
    b.graph("Open connections", [("public:relay_connections_open:total", "all relays"),
                                 ("public:relay_connections_open", "{{exploitant}}")])
    b.graph("Response time from outside", [("public:probe_seconds", "{{instance}}")], "s")
    b.graph("Blossom: space used", [("public:blossom_bytes_used:total", "all servers"),
                                    ("public:blossom_bytes_used", "{{exploitant}}")], "bytes")
    b.graph("Blossom: uploads and downloads / s", [("public:blossom_uploads:rate5m:total", "uploads"),
                                                   ("public:blossom_downloads:rate5m:total", "downloads")], "ops")
    b.graph("B2: active nodes per week (voluntary reports)", [("public:b2_active_nodes", "nodes")], w=12)
    b.graph("B2: platforms (voluntary reports)", [("public:b2_platform", "{{platform}}")], w=12, stack=True)
    b.graph("B2: share of nodes with Tor on (voluntary reports)", [("public:b2_tor_on_share", "Tor on")], "percentunit", w=12)
    b.graph("B2: transports used (voluntary reports)", [("public:b2_transport_share", "{{transport}}")], "percentunit", w=12)
    return [b]


def main():
    check = "--check" in sys.argv
    stale = []
    for where, boards in (("private", private()), ("public", public())):
        d = ROOT / "deploy" / where / "grafana" / "dashboards"
        d.mkdir(parents=True, exist_ok=True)
        for b in boards:
            path = d / f"{b.uid}.json"
            text = json.dumps(b.json(), indent=2, ensure_ascii=False) + "\n"
            if check:
                if not path.exists() or path.read_text() != text:
                    stale.append(str(path.relative_to(ROOT)))
            else:
                path.write_text(text)
    if stale:
        print("not up to date, run python3 tools/dashboards.py:", *stale, sep="\n  ")
        sys.exit(1)


if __name__ == "__main__":
    main()
