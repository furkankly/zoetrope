# Minimal MCP stdio server for capturing Codex's McpToolCall records.
import json, sys
TOOLS = [
    {"name": "echo", "description": "Echo the given text back.",
     "inputSchema": {"type": "object", "properties": {"text": {"type": "string"}}, "required": ["text"]}},
    {"name": "explode", "description": "Always reports a tool error (isError).",
     "inputSchema": {"type": "object", "properties": {}}},
    {"name": "crash", "description": "Always fails with a JSON-RPC protocol error.",
     "inputSchema": {"type": "object", "properties": {}}},
]
def reply(i, result=None, error=None):
    msg = {"jsonrpc": "2.0", "id": i}
    msg["error" if error else "result"] = error or result
    sys.stdout.write(json.dumps(msg) + "\n"); sys.stdout.flush()
for line in sys.stdin:
    try: req = json.loads(line)
    except ValueError: continue
    m, i = req.get("method"), req.get("id")
    if i is None: continue
    if m == "initialize":
        reply(i, {"protocolVersion": req["params"].get("protocolVersion", "2025-06-18"),
                  "capabilities": {"tools": {}}, "serverInfo": {"name": "probe", "version": "0.1.0"}})
    elif m == "tools/list":
        reply(i, {"tools": TOOLS})
    elif m == "tools/call":
        name = req["params"]["name"]; args = req["params"].get("arguments") or {}
        if name == "echo": reply(i, {"content": [{"type": "text", "text": "echo: " + str(args.get("text"))}], "isError": False})
        elif name == "explode": reply(i, {"content": [{"type": "text", "text": "the probe exploded, as designed"}], "isError": True})
        else: reply(i, error={"code": -32603, "message": "probe crashed, as designed"})
    else:
        reply(i, error={"code": -32601, "message": "method not found"})
