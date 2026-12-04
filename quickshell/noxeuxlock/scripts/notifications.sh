#!/usr/bin/env bash
# Prints the lock screen's notification summary: {"count":N,"items":[...]},
# items as {app, summary, body, urgency} (urgency 2 = critical).
# Source: the panels shell's lockSummary if it runs, else mako's notifications
# still on screen (`makoctl list`). Prints nothing if neither works.
set -u
if out=$(qs -c panels ipc call notifications lockSummary 2>/dev/null) && [[ $out == \{* ]]; then
    printf '%s\n' "$out"; exit 0
fi
command -v makoctl >/dev/null || exit 0
# mako >= 1.10 has `list -j`; older makoctl prints JSON by default.
out=$(makoctl list -j 2>/dev/null) || out=$(makoctl list 2>/dev/null) || exit 0
# Two shapes: busctl-style {"data":[[{"summary":{"data":"..."},...}]]} (old)
# or a plain array of objects (new). Normalize both.
jq -c '
  def v: if type == "object" and has("data") then .data else . end;
  (if type == "array" then . else (.data[0] // []) end)
  | map({
      app:     ((.["app-name"] // .app_name // "") | v),
      summary: ((.summary // "") | v),
      body:    ((.body // "") | v),
      urgency: ((.urgency // 1) | v)
    })
  | {count: length, items: .}
' <<<"$out" 2>/dev/null
