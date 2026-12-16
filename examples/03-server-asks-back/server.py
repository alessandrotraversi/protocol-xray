"""The server asks back: elicitation.

In the middle of a tool call, the server sends its OWN request to the
host (elicitation/create) and waits for the user's answer. Through the
proxy you see a request travelling server -> host, the opposite of what
most people picture.
"""
from pydantic import BaseModel

from mcp.server.mcpserver import Context, MCPServer

mcp = MCPServer("asks-back")


class Confirm(BaseModel):
    confirm: bool


@mcp.tool()
async def delete_report(name: str, ctx: Context) -> str:
    """Delete a saved report after asking the user to confirm."""
    answer = await ctx.elicit(f"Really delete the report '{name}'?", schema=Confirm)
    if answer.action == "accept" and answer.data.confirm:
        return f"Report '{name}' deleted."
    return f"Kept report '{name}'."


if __name__ == "__main__":
    mcp.run("stdio")
