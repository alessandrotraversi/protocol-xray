"""Same server, fixed: every log goes to stderr, the protocol keeps stdout."""
import logging
import sys

from mcp.server.mcpserver import MCPServer

logging.basicConfig(stream=sys.stderr, level=logging.INFO)
log = logging.getLogger("good")

mcp = MCPServer("good")


@mcp.tool()
def greet(name: str) -> str:
    """Greet someone by name."""
    log.info("greeting %s", name)
    return f"Hello, {name}!"


if __name__ == "__main__":
    log.info("Starting greet server v1.0...")  # stderr: visible and harmless
    mcp.run("stdio")
