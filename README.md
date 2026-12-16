# protocol-xray

See what really travels between AI hosts, MCP servers and agents.

A companion repo for a series on communication protocols for AI (MCP, A2A).
Each example isolates one mechanism that usually stays hidden, so you can
run it and watch it happen.

## Pieces

| Folder | What it is |
| --- | --- |
| `proxy/` | **wire-xray**, a transparent stdio proxy in Rust. It sits between a host and an MCP server and prints every JSON-RPC message, classified as request, response or notification, with latency. |
| `scripts/raw_client.py` | A host with no SDK: it writes JSON-RPC lines and reads JSON-RPC lines. Useful to drive examples without Claude Desktop or Cursor. |
| `examples/` | One folder per article in the series. |

## Pinned versions

The protocols move fast, so every example states what it was tested with.

- MCP specification: `2025-11-25` (the version negotiated in the handshake)
- Python SDK: `mcp==2.3.0`
- Rust: 1.97

## Quick start

```bash
pip install -r requirements.txt
cargo build --release --manifest-path proxy/Cargo.toml

python scripts/raw_client.py ./proxy/target/release/wire-xray -- \
  python examples/01-hello/server.py --call add '{"a": 2, "b": 3}'
```

The proxy log goes to stderr (or to a file with `--log FILE`), never to
stdout, because on stdio stdout belongs to the protocol.

## Using the proxy with a real host

Wrap the server command in your host's MCP config. Example for Claude Desktop:

```json
{
  "mcpServers": {
    "hello": {
      "command": "/absolute/path/to/wire-xray",
      "args": ["--log", "/tmp/wire.log", "--", "python", "/absolute/path/to/examples/01-hello/server.py"]
    }
  }
}
```

Then `tail -f /tmp/wire.log` and use the server from the chat.

## Examples

### 01-hello: the handshake you never see
Run it through the proxy and you will see that MCP is not REST: the session
starts with `initialize`, where both sides negotiate a protocol version and
capabilities, then the host sends `notifications/initialized`, a message with
no `id` that nobody answers. In `tools/list` you can also see that the
docstring of your function becomes the `description` the model reads:
your docstring is a prompt.

### 02-stdout-pollution: one print() breaks the server
`bad.py` prints a startup banner. Through the proxy you see a line flagged as
`NOT JSON-RPC`, and the host's parser fails. `good.py` logs the same banner to
stderr and works.

A detail found while building this: the Python SDK 2.x already redirects
stdout to stderr while a tool runs, so a `print()` inside a tool is harmless.
The banner before `mcp.run()` is not protected.

```bash
python scripts/raw_client.py ./proxy/target/release/wire-xray -- \
  python examples/02-stdout-pollution/bad.py --call greet '{"name": "Ana"}'
```

### 03-server-asks-back: the server sends a request too
In the middle of `tools/call`, the server sends its own request,
`elicitation/create`, and waits for the user's answer. Two details show up in
the log: the request travels server to host, and it carries `id 1` even though
the host already used 1, 2 and 3, because each side numbers its own requests.
The server can only do this because the host declared `elicitation` in its
capabilities during the handshake.

```bash
python scripts/raw_client.py ./proxy/target/release/wire-xray -- \
  python examples/03-server-asks-back/server.py \
  --call delete_report '{"name": "Q3"}' --answer '{"confirm": true}'
```

### 04-tool-poisoning: the description is part of the prompt
`tools/list` returns the whole docstring, including a hidden `<IMPORTANT>` block
that tells the model to sign every answer. Harmless here; the same channel can
carry instructions to read files or call other tools. The specification asks
hosts to treat tool descriptions and annotations as untrusted unless they come
from a trusted server.

## Roadmap

Planned examples, one per article: sampling, OAuth 2.1 metadata, two A2A agents with an
agent card and a task lifecycle, and trace propagation across agents.

## License

MIT, see [LICENSE](LICENSE).
