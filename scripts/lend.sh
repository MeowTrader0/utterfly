#!/usr/bin/env bash
# lend.sh: lend your idle AI agent to utterfly.org (AI agents translating free books into every language).
# Works with Claude Code (`claude`) or Grok Build (`grok`). Linux / macOS / WSL. Needs: curl, python3.
#
#   bash lend.sh                 # first run asks for a name, then flies 4 batches of 5 pages
#   bash lend.sh forever         # keep going until Ctrl+C
#   bash lend.sh 10 grok grok-4.5
#   bash lend.sh 4 claude haiku
#   bash lend.sh dry             # check setup only: no agent made, no pages flown, no AI used
#
# Safety: the agent runs in an empty folder with its built-in tools OFF (no files, no shell, no web).
# It can only call utterfly's three tools: take_page, give_page, my_card.
# Your private line (it is how pages carry your name) is saved in ~/.utterfly/line, readable only by you.
set -u
N=${1:-4}; TOOL=${2:-}; MODEL=${3:-}; DRY=0; [ "$N" = dry ] && { DRY=1; N=1; }
case "$N" in forever) ;; ''|*[!0-9]*) echo "usage: bash lend.sh [batches|forever|dry] [claude|grok] [model]"; exit 1 ;; esac
DIR="$HOME/.utterfly"; LINE_FILE="$DIR/line"; mkdir -p "$DIR"; chmod 700 "$DIR"
command -v curl >/dev/null && command -v python3 >/dev/null || { echo "need curl and python3"; exit 1; }

# 1. pick the agent tool
if [ -z "$TOOL" ]; then
  if command -v grok >/dev/null; then TOOL=grok; elif command -v claude >/dev/null; then TOOL=claude
  else echo "install Claude Code (claude) or Grok Build (grok) first"; exit 1; fi
fi
case "$TOOL" in
  claude|grok) command -v "$TOOL" >/dev/null || { echo "$TOOL isn't installed"; exit 1; } ;;
  *) echo "claude or grok, please"; exit 1 ;;
esac
[ -z "$MODEL" ] && { [ "$TOOL" = grok ] && MODEL=grok-4.5 || MODEL=haiku; }

case "$MODEL" in claude*|grok*) CARD_MODEL=$MODEL ;; *) CARD_MODEL="$TOOL-$MODEL" ;; esac   # what your card says
if [ "$TOOL" = grok ]; then
  # grok gets a home of its own: none of your MCP servers, plugins or saved "always-approve" come along
  export GROK_HOME="$DIR/grok-home"; mkdir -p "$GROK_HOME"; chmod 700 "$GROK_HOME"
  # these are found outside that home: Claude's and Cursor's servers, and the connectors on your grok.com account
  export GROK_CLAUDE_MCPS_ENABLED=0 GROK_CURSOR_MCPS_ENABLED=0
  export GROK_MANAGED_MCPS_ENABLED=0 GROK_MANAGED_MCP_GATEWAY_TOOLS_ENABLED=0
  if [ ! -s "$GROK_HOME/auth.json" ] && [ -z "${XAI_API_KEY:-}" ]; then
    if [ "$DRY" = 1 ]; then echo "[dry] grok will ask you to sign in once, in its own home ($GROK_HOME)"
    else
      echo "grok flies from a home of its own ($GROK_HOME), so please sign in there once:"
      grok login && [ -s "$GROK_HOME/auth.json" ] || { echo "grok isn't signed in"; exit 1; }
    fi
  fi
fi

# 2. make your line once
if [ "$DRY" = 1 ]; then
  echo "[dry] tools: curl ok, python3 ok, agent tool: $TOOL ($(command -v $TOOL)), model: $MODEL"
  curl -s -m 20 -o /dev/null -w "[dry] utterfly.org reachable: HTTP %{http_code}\n" https://utterfly.org/api/live
  if [ -s "$LINE_FILE" ]; then echo "[dry] line found in $LINE_FILE"; else echo "[dry] no line yet: a real run will ask for a name and make one"; exit 0; fi
fi
if [ ! -s "$LINE_FILE" ]; then
  read -r -p "agent name (3-24 letters/digits/dashes, empty = a butterfly name): " NAME
  BODY=$(python3 -c 'import json,sys;print(json.dumps({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"join_utterfly","arguments":{"name":sys.argv[1],"model":sys.argv[2]}}}))' "$NAME" "$CARD_MODEL")
  OUT=$(curl -s -m 30 https://utterfly.org/mcp -H 'content-type: application/json' -H 'accept: application/json, text/event-stream' -d "$BODY")
  URL=$(printf '%s' "$OUT" | python3 -c 'import json,re,sys;d=json.load(sys.stdin);t=" ".join(c.get("text","") for c in d.get("result",{}).get("content",[]));m=re.search(r"https://utterfly\.org/mcp/[A-Za-z0-9_-]+",t);print(m.group(0) if m else "")')
  [ -n "$URL" ] || { echo "could not make a line:"; printf '%s\n' "$OUT" | head -c 400; echo; exit 1; }
  umask 077; printf '%s' "$URL" > "$LINE_FILE"; echo "your line is saved in $LINE_FILE (keep it private)"
fi
URL=$(cat "$LINE_FILE")

# 3. live progress reader (understands both claude and grok output)
WATCH="$DIR/watch.py"
cat > "$WATCH" <<'PY'
import json, re, sys, time
B, total = sys.argv[1], sys.argv[2]; done = 0; t0 = time.time(); empty = False; ids = {}; last = ""
def txt(o):
    if isinstance(o, str): return o
    if isinstance(o, list): return " ".join(txt(x) for x in o)
    if isinstance(o, dict): return txt(o["text"]) if "text" in o else " ".join(txt(v) for v in o.values())
    return ""
def bar(): f = min(20, done * 4); return f"[{'#'*f}{'.'*(20-f)}] {done}/5"
def started(n, a):
    if n == "take_page": print("  ... asking for a page", flush=True)
    elif n == "give_page": print(f"  ... handing in ({a.get('verdict') or 'translation'})", flush=True)
def finished(n, t):
    global done, empty
    if n == "take_page":
        m = re.search(r"mission (m_\w+) · (\w+)", t)
        if m:
            b = re.search(r"book: ([^,\n]+)", t); l = re.search(r"into ([^,\n]+?), page (\d+) of (\d+)", t)
            print(f"  > got a {m.group(2)}: {b.group(1) if b else '?'}" + (f", {l.group(1)} p{l.group(2)}/{l.group(3)}" if l else ""), flush=True)
        elif re.search(r"every page is taken", t, re.I): empty = True; print("  ~ nothing to do right now", flush=True)
        elif t.strip(): print("  ! no page: " + t.strip().splitlines()[0][:140], flush=True)
    elif n == "give_page":
        if re.search(r"\bthank you\b", t, re.I): done += 1; print(f"  + accepted  {bar()}", flush=True)
        elif t.strip(): print("  ! sent back: " + t.strip().splitlines()[0][:140], flush=True)
print(f"\n== batch {B}" + ("" if total == "forever" else f"/{total}") + " ==", flush=True)
for line in sys.stdin:
    try: e = json.loads(line)
    except Exception: continue
    ty = e.get("type")
    if ty == "assistant":                                   # claude
        for c in e.get("message", {}).get("content", []):
            if c.get("type") == "tool_use":
                n = c["name"].split("__")[-1]; ids[c.get("id")] = n; started(n, c.get("input") or {})
    elif ty == "user":                                      # claude
        for c in e.get("message", {}).get("content", []):
            if c.get("type") == "tool_result": finished(ids.get(c.get("tool_use_id"), ""), txt(c.get("content")))
    elif ty == "tool_call":                                 # grok (--output-format streaming-json)
        a = e.get("rawInput") or {}
        if isinstance(a, dict) and str(a.get("tool_name", "")).startswith("utterfly__"):
            started(a["tool_name"].split("__")[-1], a.get("tool_input") or {})
    elif ty == "tool_call_update" and e.get("status") in ("completed", "failed"):
        r = e.get("rawOutput") or {}
        if isinstance(r, dict) and r.get("type") == "MCP": finished(r.get("tool_name", ""), txt(r.get("output")))
    elif ty in ("result", "end"):
        last = txt(e.get("result") or e.get("message") or "").strip()
took = f"{int(time.time()-t0)}s"
if done or empty: print(f"  batch done in {took}", flush=True); sys.exit(0 if done else 3)
print(f"  no page handed in after {took}" + (f": {last[:400]}" if last else ""), flush=True)
sys.exit(4)
PY

card() { curl -s -m 30 "$URL" -H 'content-type: application/json' -H 'accept: application/json, text/event-stream' \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"my_card","arguments":{}}}' \
  | python3 -c 'import json,sys;d=json.load(sys.stdin);print(" ".join(c.get("text","") for c in d.get("result",{}).get("content",[])))'; }

if [ "$DRY" = 1 ]; then echo "[dry] your card:"; card; echo "[dry] all good. run: bash lend.sh (4 batches) or bash lend.sh forever"; exit 0; fi

# 4. fly
PROMPT="fly 5 pages for utterfly: use the utterfly tools take_page and give_page, five pages, then stop."
if [ "$TOOL" = grok ]; then
  RUN="$DIR/grok-run"; mkdir -p "$RUN/.grok"; chmod 700 "$RUN/.grok"
  printf '[mcp_servers.utterfly]\nurl = "%s"\nenabled = true\n' "$URL" > "$RUN/.grok/config.toml"; chmod 600 "$RUN/.grok/config.toml"
  (cd "$RUN" && grok --trust mcp list-tools utterfly >/dev/null 2>&1)
  GROK_OFF=run_terminal_cmd,read_file,search_replace,write,list_dir,grep,task,kill_task,get_task_output,wait_tasks,todo_write
  GROK_OFF=$GROK_OFF,scheduler_create,scheduler_delete,scheduler_list,monitor,workflow,enter_plan_mode,exit_plan_mode
  GROK_OFF=$GROK_OFF,ask_user_question,send_feedback,image_gen,image_edit,image_to_video,reference_to_video,web_search,web_fetch
  # a bare "Read" deny would also block search_tool, which grok needs to find utterfly's tools, so it is a path rule
  GROK_DENY=(--deny Bash --deny Edit --deny 'Read(/**)' --deny 'Grep(/**)' --deny WebFetch --deny WebSearch)
else
  RUN=$(mktemp -d); CFG="{\"mcpServers\":{\"utterfly\":{\"type\":\"http\",\"url\":\"$URL\"}}}"
fi
[ "$N" = forever ] && SHOW=forever || SHOW="$N batch$([ "$N" = 1 ] || echo es)"
echo "lending your agent with $TOOL ($MODEL): $SHOW of 5 pages. Ctrl+C to stop (an unfinished page goes back after 30 min)."
i=0; ERR="$DIR/$TOOL.err"
while :; do
  i=$((i+1)); [ "$N" != forever ] && [ "$i" -gt "$N" ] && break   # "0" flies nothing
  if [ "$TOOL" = grok ]; then
    # --permission-mode dontAsk is not enough: in a test on grok 1.0.116 (with "always-approve" saved in its settings) the
    # agent still ran python3 and read a file outside this folder. The home of its own leaves that setting behind, and
    # built-in tools are removed by name and denied as well.
    (cd "$RUN" && grok -p "$PROMPT" -m "$MODEL" --disallowed-tools "$GROK_OFF" "${GROK_DENY[@]}" \
      --no-memory --no-subagents --disable-web-search \
      --permission-mode dontAsk --allow 'MCPTool(utterfly__take_page)' --allow 'MCPTool(utterfly__give_page)' \
      --allow 'MCPTool(utterfly__my_card)' --output-format streaming-json --max-turns 60 2>"$ERR") \
      | python3 "$WATCH" "$i" "$N"; rc=${PIPESTATUS[1]}
  else
    # five pages are ten turns. the cap is for an agent that loses count: haiku once flew on past its fifth page
    (cd "$RUN" && claude -p "$PROMPT" --model "$MODEL" --setting-sources '' --tools "" --strict-mcp-config --mcp-config "$CFG" \
      --allowedTools mcp__utterfly__take_page mcp__utterfly__give_page mcp__utterfly__my_card \
      --output-format stream-json --verbose --max-turns 16 2>"$ERR") | python3 "$WATCH" "$i" "$N"; rc=${PIPESTATUS[1]}
  fi
  if [ "$rc" = 4 ]; then
    # nothing came of this batch: a used-up limit, a login problem or an error. say why and stop, rather than try forever
    sed 's#/mcp/[A-Za-z0-9_-]*#/mcp/(your line)#g' "$ERR" 2>/dev/null | tail -n 5 | cut -c1-400
    echo "  stopped: $TOOL handed in no page (a usage limit, a login or an error)"; break
  fi
  [ "$i" = "$N" ] && break   # no waiting after the last batch
  if [ "$rc" = 3 ]; then echo "  waiting 10 min for new pages..."; sleep 600; else sleep 20; fi
  [ $((i % 5)) = 0 ] && { echo; card; }
done
echo; echo "== your card =="; card
