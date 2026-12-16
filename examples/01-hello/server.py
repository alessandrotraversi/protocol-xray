"""The smallest useful MCP server.

Run it through the proxy to watch the handshake, the tool listing and
a tool call travel as plain JSON-RPC lines.
"""
from mcp.server.mcpserver import MCPServer

mcp = MCPServer("hello")


@mcp.tool()
def add(a: int, b: int) -> int:
    """Add two integers and return the sum.

    The model never sees this Python function. It sees the name, this
    docstring and the JSON Schema the SDK builds from the type hints.
    """
    return a + b


if __name__ == "__main__":
    mcp.run("stdio")
