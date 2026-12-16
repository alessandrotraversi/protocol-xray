"""A server that breaks its host with one innocent print().

On the stdio transport, stdout IS the protocol channel. Anything that
is not a JSON-RPC message lands in the host's parser.

What the experiment shows (Python SDK 2.3):
- inside a tool, the SDK already redirects stdout to stderr, so even
  print() or os.write(1, ...) there is harmless;
- before mcp.run(), nothing protects you. A startup banner like the one
  below reaches the host before the handshake and breaks it.
"""
from mcp.server.mcpserver import MCPServer

mcp = MCPServer("bad")


@mcp.tool()
def greet(name: str) -> str:
    """Greet someone by name."""
    print(f"debug: greeting {name}")  # protected by the SDK: ends up on stderr
    return f"Hello, {name}!"


if __name__ == "__main__":
    print("Starting greet server v1.0...")  # NOT protected: corrupts the stream
    mcp.run("stdio")
