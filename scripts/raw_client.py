"""A host with no SDK: it writes JSON-RPC lines and reads JSON-RPC lines.

Usage:
  python scripts/raw_client.py <server command...> [--call TOOL JSON_ARGS] [--answer JSON]

--answer: what the "user" replies if the server sends elicitation/create.

Example:
  python scripts/raw_client.py ./proxy/target/release/wire-xray -- \
      python examples/01-hello/server.py --call add '{"a": 2, "b": 3}'
"""
import json
import subprocess
import sys

PROTOCOL_VERSION = "2025-11-25"


def main() -> None:
    argv = sys.argv[1:]
    call = None
    answer = None
    if "--answer" in argv:
        i = argv.index("--answer")
        answer = json.loads(argv[i + 1])
        argv = argv[:i] + argv[i + 2:]
    if "--call" in argv:
        i = argv.index("--call")
        call = (argv[i + 1], json.loads(argv[i + 2]))
        argv = argv[:i]

    proc = subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    next_id = 0

    def send(msg: dict) -> None:
        proc.stdin.write(json.dumps(msg) + "\n")
        proc.stdin.flush()

    def request(method: str, params: dict) -> dict:
        nonlocal next_id
        next_id += 1
        send({"jsonrpc": "2.0", "id": next_id, "method": method, "params": params})
        while True:
            line = proc.stdout.readline()
            if not line:
                raise SystemExit("server closed the connection")
            try:
                msg = json.loads(line)
            except json.JSONDecodeError:
                raise SystemExit(f"host parser choked on non-JSON stdout: {line!r}")
            if "method" in msg and "id" in msg:
                # The server is asking US something (e.g. elicitation/create).
                if msg["method"] == "elicitation/create" and answer is not None:
                    send({"jsonrpc": "2.0", "id": msg["id"],
                          "result": {"action": "accept", "content": answer}})
                else:
                    send({"jsonrpc": "2.0", "id": msg["id"],
                          "error": {"code": -32601, "message": "Method not found"}})
                continue
            if msg.get("id") == next_id:
                return msg

    request("initialize", {
        "protocolVersion": PROTOCOL_VERSION,
        # Declaring elicitation is what allows the server to ask back.
        "capabilities": {"elicitation": {}} if answer is not None else {},
        "clientInfo": {"name": "raw-client", "version": "0.1"},
    })
    send({"jsonrpc": "2.0", "method": "notifications/initialized"})
    request("tools/list", {})
    if call:
        result = request("tools/call", {"name": call[0], "arguments": call[1]})
        print(json.dumps(result.get("result", result), indent=2), file=sys.stderr)

    proc.stdin.close()  # end of session on stdio
    proc.wait(timeout=5)


if __name__ == "__main__":
    main()
