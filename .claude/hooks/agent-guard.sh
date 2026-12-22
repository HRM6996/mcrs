#!/bin/sh
py=python3
python3 -c '' >/dev/null 2>&1 || py='py -3'
exec $py -c '
import json, sys
tool_input = json.load(sys.stdin).get("tool_input", {})
kind = tool_input.get("subagent_type")

if kind in ("Explore", "log-reader") and tool_input.get("model") != "haiku":
    out = {"hookEventName": "PreToolUse", "permissionDecision": "allow", "permissionDecisionReason": kind + " runs on haiku.", "updatedInput": dict(tool_input, model="haiku")}
    json.dump({"hookSpecificOutput": out}, sys.stdout)
'
