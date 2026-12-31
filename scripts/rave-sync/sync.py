#!/usr/bin/env python3
"""One-way mirror of the active MistVesper GitHub Project into a Rave board."""

from __future__ import annotations

import base64
import hashlib
import json
import os
import re
import sys
import time
import urllib.error
import urllib.request
from datetime import datetime, timezone

GH_ORG = os.environ.get("RAVESYNC_GH_ORG", "MistVesper")
RAVEMCP_URL = os.environ.get("RAVEMCP_URL", "https://mail.wanzhao.me/api/mcp")
BOARD_NAME = os.environ.get("RAVESYNC_BOARD_NAME", "lemma product")
PROJECT_TITLE_RE = re.compile(r"^Lemma Product (\d{4})$")
NOTES_BOUNDARY = "*── 以下为个人笔记（同步时保留） ──*"
LEGACY_NOTES_BOUNDARY = "<!-- gp-end -->"
MARKER_RE = re.compile(
    r"(?:^<!-- gp:([A-Za-z0-9_-]+) h:([0-9a-f]{16}) -->|#gp=([A-Za-z0-9_-]+)&h=([0-9a-f]{16})\))",
    re.M,
)
FENCE_RE = re.compile(r"(^```[^\n]*\n[\s\S]*?^```[ \t]*$)", re.M)
HTML_COMMENT_RE = re.compile(r"<!--[\s\S]*?-->")
STATUS_ROLE = {
    "backlog": None,
    "todo": "NEEDS-ACTION",
    "in progress": "IN-PROCESS",
    "done": "COMPLETED",
}
MAX_BODY_CHARS = 20_000
BATCH_SIZE = 50
RATE_WINDOW = 60.0
RATE_BUDGET = 50

PROJECTS_QUERY = """
query($org: String!, $after: String) {
  organization(login: $org) {
    projectsV2(first: 100, after: $after, query: "Lemma Product") {
      pageInfo { hasNextPage endCursor }
      nodes { id number title closed template url }
    }
  }
}
"""

FIELDS_AND_ITEMS_QUERY = """
query($id: ID!, $after: String) {
  node(id: $id) {
    ... on ProjectV2 {
      fields(first: 100) {
        nodes {
          __typename
          ... on ProjectV2Field { name dataType }
          ... on ProjectV2SingleSelectField { name options { name } }
        }
      }
      items(first: 100, after: $after) {
        pageInfo { hasNextPage endCursor }
        nodes {
          id
          fieldValues(first: 50) {
            nodes {
              __typename
              ... on ProjectV2ItemFieldSingleSelectValue {
                name
                field { ... on ProjectV2SingleSelectField { name } }
              }
              ... on ProjectV2ItemFieldDateValue { date field { ... on ProjectV2Field { name } } }
            }
          }
          content {
            __typename
            ... on Issue {
              id number state title body url
              milestone { title dueOn }
              labels(first: 20) { nodes { name } }
            }
            ... on PullRequest {
              id number state title body url
              milestone { title dueOn }
              labels(first: 20) { nodes { name } }
            }
            ... on DraftIssue { id title body }
          }
        }
      }
    }
  }
}
"""


def post_json(url: str, headers: dict, payload: dict, retries: int = 4) -> dict:
    body = json.dumps(payload, ensure_ascii=False).encode("utf-8")
    last_error = "request failed"
    for attempt in range(retries):
        req = urllib.request.Request(url, data=body, method="POST", headers=headers)
        try:
            with urllib.request.urlopen(req, timeout=45) as resp:
                return json.loads(resp.read().decode("utf-8"))
        except urllib.error.HTTPError as e:
            detail = e.read().decode("utf-8", errors="replace")[:600]
            last_error = f"HTTP {e.code}: {detail}"
            if e.code in (429, 500, 502, 503, 504) and attempt < retries - 1:
                retry_after = e.headers.get("Retry-After") if e.headers else None
                delay = float(retry_after) if retry_after and retry_after.isdigit() else 5 * (attempt + 1)
                time.sleep(delay)
                continue
            raise RuntimeError(last_error) from None
        except (urllib.error.URLError, TimeoutError) as e:
            last_error = f"network error: {e}"
            if attempt < retries - 1:
                time.sleep(5 * (attempt + 1))
                continue
            raise RuntimeError(last_error) from None
    raise RuntimeError(last_error)


def unwrap_mcp_text(result: dict) -> dict:
    texts = [b.get("text", "") for b in result.get("content", []) if b.get("type") == "text"]
    if result.get("isError"):
        raise RuntimeError("MCP tool error: " + " ".join(texts)[:600])
    text = "".join(texts)
    start_marker = text.find("<<<UNTRUSTED_DATA")
    if start_marker >= 0:
        body_start = text.index("\n", start_marker) + 1
        body_end = text.rindex("\n<<<END_UNTRUSTED_DATA")
        return json.loads(text[body_start:body_end])
    return json.loads(text)


class Rave:
    def __init__(self, token: str):
        self.token = token
        self.next_id = 0
        self.call_times: list[float] = []

    def call(self, tool: str, args: dict) -> dict:
        now = time.time()
        self.call_times = [t for t in self.call_times if now - t < RATE_WINDOW]
        if len(self.call_times) >= RATE_BUDGET:
            wait = RATE_WINDOW - (now - self.call_times[0]) + 1
            print(f"Rate pacing: waiting {wait:.0f}s before next Rave call.")
            time.sleep(max(wait, 1))
        self.call_times.append(time.time())
        self.next_id += 1
        headers = {
            "Authorization": f"Bearer {self.token}",
            "Content-Type": "application/json",
            "Accept": "application/json",
            "User-Agent": "lemma-rave-sync",
        }
        payload = {
            "jsonrpc": "2.0",
            "id": self.next_id,
            "method": "tools/call",
            "params": {"name": tool, "arguments": args},
        }
        for attempt in range(4):
            resp = post_json(RAVEMCP_URL, headers, payload)
            if "error" in resp:
                raise RuntimeError(f"MCP RPC error from {tool}: {resp['error']}")
            result = resp.get("result", {})
            if result.get("isError") and attempt < 3:
                txt = " ".join(b.get("text", "") for b in result.get("content", []))
                m = re.search(r"try again in (\d+) s", txt)
                if "Rate limit" in txt or m:
                    time.sleep((int(m.group(1)) + 2) if m else 20)
                    continue
            return unwrap_mcp_text(result)
        raise RuntimeError(f"Rave tool {tool} failed after retries")

    def find_board(self, wanted_name: str) -> tuple[dict, list[dict]]:
        first = self.call("list_tasks", {"status": "open", "archived": "exclude"})
        lists = first.get("lists") or []
        matches = [l for l in lists if str(l.get("name", "")).strip().lower() == wanted_name.strip().lower()]
        if not matches:
            names = [l.get("name") for l in lists]
            raise RuntimeError(
                f"Rave board {wanted_name!r} not found. Rename a board in Rave to {wanted_name!r} first. "
                f"Existing lists: {names}"
            )
        if len(matches) > 1:
            raise RuntimeError(f"Multiple Rave lists match {wanted_name!r}; keep only one.")
        board_list = matches[0]
        if not board_list.get("can_write", True):
            raise RuntimeError(f"Rave list {board_list.get('name', '')!r} is read-only for this token.")

        tasks: list[dict] = []
        t_args: dict = {"list_id": board_list["id"], "status": "all", "archived": "include"}
        cursor = None
        while True:
            if cursor:
                t_args["cursor"] = cursor
            page = self.call("list_tasks", t_args)
            tasks.extend(page.get("tasks", []))
            cursor = page.get("next_cursor")
            if not cursor:
                break
        return board_list, tasks


def gql(token: str, query: str, variables: dict) -> dict:
    headers = {
        "Authorization": f"Bearer {token}",
        "Content-Type": "application/json",
        "User-Agent": "lemma-rave-sync",
    }
    resp = post_json("https://api.github.com/graphql", headers, {"query": query, "variables": variables})
    if resp.get("errors"):
        msgs = "; ".join(e.get("message", str(e)) for e in resp["errors"])
        raise RuntimeError(f"GitHub GraphQL error: {msgs}")
    return resp["data"]


def pick_active_project(token: str, org: str) -> dict:
    nodes: list[dict] = []
    after = None
    while True:
        data = gql(token, PROJECTS_QUERY, {"org": org, "after": after})
        conn = (data.get("organization") or {}).get("projectsV2") or {}
        nodes.extend(conn.get("nodes", []))
        if not conn.get("pageInfo", {}).get("hasNextPage"):
            break
        after = conn["pageInfo"]["endCursor"]

    candidates = []
    for p in nodes:
        m = PROJECT_TITLE_RE.fullmatch(p.get("title", "").strip())
        if m and not p.get("closed") and not p.get("template"):
            candidates.append((int(m.group(1)), p))
    if not candidates:
        raise RuntimeError(f"No open non-template 'Lemma Product <year>' project found in org {org}.")

    current_year = datetime.now(timezone.utc).year
    exact = [p for y, p in candidates if y == current_year]
    if exact:
        chosen = exact[0]
    elif len(candidates) == 1:
        chosen = candidates[0][1]
    else:
        future = sorted((y, p) for y, p in candidates if y > current_year)
        if not future:
            raise RuntimeError(
                f"Ambiguous open projects: {[p['title'] for _, p in candidates]} "
                f"(current UTC year {current_year}). Close finished years' projects on GitHub."
            )
        chosen = future[0][1]
    print(f"Active GitHub Project: {chosen['title']} (#{chosen['number']}) {chosen['url']}")
    return chosen


def plan_columns(status_options: list[str]) -> list[tuple[str, str | None]]:
    used: set[str] = set()
    planned: list[tuple[str, str | None]] = []
    for name in status_options:
        role = STATUS_ROLE.get(name.strip().lower())
        if role and role in used:
            role = None
        if role:
            used.add(role)
        planned.append((name, role))
    return planned


def fetch_items(token: str, project_id: str) -> tuple[list[str], list[dict]]:
    items: list[dict] = []
    status_options: list[str] = []
    after = None
    while True:
        data = gql(token, FIELDS_AND_ITEMS_QUERY, {"id": project_id, "after": after})
        node = data.get("node") or {}
        if not status_options:
            for f in (node.get("fields") or {}).get("nodes", []):
                if f.get("__typename") == "ProjectV2SingleSelectField" and f.get("name") == "Status":
                    status_options = [o["name"] for o in f.get("options", [])]
        conn = node.get("items") or {}
        items.extend(conn.get("nodes", []))
        if not conn.get("pageInfo", {}).get("hasNextPage"):
            break
        after = conn["pageInfo"]["endCursor"]
    return status_options or ["Backlog", "Todo", "In Progress", "Done"], items


def strip_html_comments(text: str) -> str:
    chunks = FENCE_RE.split(text)
    cleaned: list[str] = []
    for i, chunk in enumerate(chunks):
        if i % 2 == 1:
            cleaned.append(chunk)
        else:
            part = HTML_COMMENT_RE.sub("", chunk)
            cleaned.append(re.sub(r"\n{3,}", "\n\n", part))
    return "".join(cleaned).strip()


def parse_marker(notes: str) -> tuple[str, str, bool] | None:
    m = MARKER_RE.search(notes[:300])
    if not m:
        return None
    if m.group(1):
        return m.group(1), m.group(2), True
    return m.group(3), m.group(4), False


def extract_user_tail(old_notes: str) -> str:
    for boundary in (NOTES_BOUNDARY, LEGACY_NOTES_BOUNDARY):
        if boundary in old_notes:
            return old_notes.split(boundary, 1)[1]
    return f"\n\n{old_notes}" if old_notes.strip() else ""


def build_card(item: dict, valid_columns: list[str], project_url: str) -> dict | None:
    content = item.get("content") or {}
    kind = content.get("__typename")
    if kind not in ("Issue", "PullRequest", "DraftIssue"):
        return None

    status_name = None
    target_date = None
    for fv in (item.get("fieldValues") or {}).get("nodes", []):
        fname = ((fv.get("field") or {}).get("name")) or ""
        if fv.get("__typename") == "ProjectV2ItemFieldSingleSelectValue" and fname == "Status":
            status_name = fv.get("name")
        elif fv.get("__typename") == "ProjectV2ItemFieldDateValue" and fname == "Target date":
            target_date = fv.get("date")

    fallback_col = "Backlog" if "Backlog" in valid_columns else valid_columns[0]
    column = status_name if status_name in valid_columns else fallback_col

    if kind == "DraftIssue":
        key = "draft:" + item["id"]
        title = content.get("title") or "(untitled draft)"
        card_title = title
        link_label = "Draft card in GitHub Project"
        base_url = project_url.split("#", 1)[0]
        state = "DRAFT"
        milestone = None
    else:
        key = content["id"]
        num = content.get("number")
        title = content.get("title") or "(untitled)"
        prefix = "PR #" if kind == "PullRequest" else "#"
        card_title = f"{prefix}{num} {title}"
        link_label = f"{prefix}{num} on GitHub"
        base_url = (content.get("url") or project_url).split("#", 1)[0]
        state = content.get("state", "")
        milestone = content.get("milestone")

    due = None
    if state == "OPEN" and column.strip().lower() != "done":
        if target_date:
            due = target_date[:10]
        elif milestone and milestone.get("dueOn"):
            due = milestone["dueOn"][:10]

    labels = [l["name"] for l in (content.get("labels") or {}).get("nodes", [])]
    body_parts: list[str] = []
    if milestone and milestone.get("title"):
        body_parts.append(f"Milestone: {milestone['title']}")
    if labels:
        body_parts.append("Labels: " + ", ".join(labels))
    clean_body = strip_html_comments(content.get("body") or "")
    if len(clean_body) > MAX_BODY_CHARS:
        clean_body = clean_body[:MAX_BODY_CHARS] + "\n\n… (truncated)"
    if clean_body:
        body_parts.append(clean_body)

    token = base64.urlsafe_b64encode(key.encode("utf-8")).decode("ascii").rstrip("=")
    digest_src = json.dumps(
        {"v": 2, "title": card_title, "link_label": link_label, "link_url": base_url, "parts": body_parts},
        ensure_ascii=False,
        sort_keys=True,
    )
    digest = hashlib.sha256(digest_src.encode("utf-8")).hexdigest()[:16]
    link_md = f"[{link_label}]({base_url}#gp={token}&h={digest})"
    core_text = "\n\n".join([link_md, *body_parts])
    upstream_notes = f"{core_text}\n\n---\n\n{NOTES_BOUNDARY}"

    return {
        "token": token,
        "title": card_title,
        "column": column,
        "due": due,
        "upstream_notes": upstream_notes,
        "hash": digest,
        "kind": kind,
    }


def main() -> int:
    dry_run = "--dry-run" in sys.argv or os.environ.get("DRY_RUN", "").strip().lower() in ("1", "true")
    gh_token = os.environ.get("RAVESYNC_GH_PAT", "").strip()
    rave_token = os.environ.get("RAVEMCP_TOKEN", "").strip()
    if not gh_token:
        print("Missing env RAVESYNC_GH_PAT (GitHub PAT with read:project).", file=sys.stderr)
        return 2
    if not rave_token:
        print("Missing env RAVEMCP_TOKEN (Rave token with tasks.read/tasks.write).", file=sys.stderr)
        return 2

    project = pick_active_project(gh_token, GH_ORG)
    status_options, raw_items = fetch_items(gh_token, project["id"])
    planned_cols = plan_columns(status_options)
    valid_columns = [name for name, _ in planned_cols]

    cards = [card for it in raw_items if (card := build_card(it, valid_columns, project["url"]))]
    if not cards:
        print("GitHub returned 0 project items; aborting without touching Rave (safety breaker).", file=sys.stderr)
        return 1

    rave = Rave(rave_token)
    board_list, existing_tasks = rave.find_board(BOARD_NAME)
    existing_cols = board_list.get("columns") or []
    print(f"Rave target board: {board_list['name']!r} (list_id={board_list['id']}, {len(existing_tasks)} existing cards).")

    current_col_pairs = [(d["name"], d.get("status")) for d in existing_cols]
    columns_need_update = current_col_pairs != planned_cols
    col_id_by_name = {} if columns_need_update else {c["name"]: c["id"] for c in existing_cols}

    by_token: dict[str, tuple[dict, str, bool]] = {}
    for t in existing_tasks:
        parsed = parse_marker(t.get("notes") or "")
        if parsed and parsed[0] not in by_token:
            by_token[parsed[0]] = (t, parsed[1], parsed[2])

    creates: list[dict] = []
    updates: list[dict] = []
    unchanged = 0
    needed_tokens: set[str] = set()

    for c in cards:
        needed_tokens.add(c["token"])
        if c["token"] not in by_token:
            creates.append(c)
            continue
        row, old_hash, is_legacy = by_token[c["token"]]
        is_archived = bool(row.get("archived"))
        current_col_id = col_id_by_name.get(c["column"], "")
        move_needed = is_archived or (row.get("column") != current_col_id and row.get("column") != c["column"])
        due_val = row.get("due")
        existing_due = str(due_val)[:10] if due_val else None
        due_mismatch = existing_due != c["due"]
        hash_changed = is_legacy or old_hash != c["hash"]
        title_changed = row.get("title") != c["title"]

        if not (move_needed or due_mismatch or hash_changed or title_changed):
            unchanged += 1
            continue

        change: dict = {"task_id": row["id"]}
        if title_changed:
            change["title"] = c["title"]
        if due_mismatch:
            change["due"] = c["due"]
        if is_archived:
            change["archived"] = False
        if move_needed:
            change["column"] = c["column"]
            change["position"] = "bottom"
        if hash_changed:
            full = rave.call("get_task", {"task_id": row["id"]})
            change["notes"] = c["upstream_notes"] + extract_user_tail(full.get("notes") or "")
        updates.append(change)

    archives: list[str] = []
    for tok, (row, _, _) in by_token.items():
        if tok not in needed_tokens and not row.get("archived"):
            archives.append(row["id"])
            updates.append({"task_id": row["id"], "archived": True})

    if dry_run:
        print("\n=== DRY-RUN SUMMARY (no writes made) ===")
        print(
            f"Project items: {len(cards)} | Creates: {len(creates)} | Updates: {len(updates)} | "
            f"Archives: {len(archives)} | Unchanged: {unchanged}"
        )
        print(f"Columns (update_needed={columns_need_update}): {planned_cols}")
        by_col: dict[str, list[dict]] = {name: [] for name in valid_columns}
        for c in cards:
            by_col[c["column"]].append(c)
        for col in valid_columns:
            print(f"\n[{col}] ({len(by_col[col])})")
            for c in by_col[col]:
                print(f"  - due={c['due'] or '-'} | {c['kind']} | {c['title']}")
        return 0

    if columns_need_update:
        existing_id_by_name = {d["name"]: d["id"] for d in existing_cols}
        payload_cols = [
            {"name": name, "status": st, **({"id": existing_id_by_name[name]} if name in existing_id_by_name else {})}
            for name, st in planned_cols
        ]
        res = rave.call("set_board_columns", {"list_id": board_list["id"], "columns": payload_cols})
        col_id_by_name = {d["name"]: d["id"] for d in res.get("columns", [])}
    print(f"Columns ready: {list(col_id_by_name.keys())}")

    created_ok = 0
    failed_creates = []
    for c in creates:
        args = {
            "list_id": board_list["id"],
            "title": c["title"],
            "notes": c["upstream_notes"],
            "column": col_id_by_name.get(c["column"], c["column"]),
            "position": "bottom",
        }
        if c["due"] is not None:
            args["due"] = c["due"]
        try:
            rave.call("create_task", args)
            created_ok += 1
        except Exception as e:
            failed_creates.append({"title": c["title"], "error": str(e)})

    failed_updates = []
    for i in range(0, len(updates), BATCH_SIZE):
        res = rave.call("update_tasks", {"changes": updates[i : i + BATCH_SIZE]})
        for r in res.get("results", []):
            if not r.get("ok"):
                failed_updates.append(r)

    total_failed = len(failed_creates) + len(failed_updates)
    print(
        f"Sync complete on {board_list['name']!r}: created={created_ok}, "
        f"updated={len(updates)}, archived={len(archives)}, unchanged={unchanged}, failed={total_failed}."
    )
    if total_failed:
        print(
            f"ERROR: failed_creates={len(failed_creates)} {failed_creates[:5]}; "
            f"failed_updates={len(failed_updates)} {failed_updates[:5]}",
            file=sys.stderr,
        )
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
