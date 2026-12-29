Rev: 2 | Updated: 2026-12-30

# MCP servers (U-32, U-33, U-37)

- BH-mcp-01 `/mcp claude` and `/mcp codex` list that tool's MCP servers and the actions for them; `/mcp` shows both.
- BH-mcp-02 They open in the view they were typed in, under BH-plug-09, BH-plug-10 and BR-plug-11.
- BR-mcp-03 Codex appears only when the user has installed Codex.
- BR-mcp-04 The list comes from the tools' saved settings. Showing it starts and contacts no server.
- BH-mcp-05 "Check" connects to the servers through the tool itself and shows each one's result. The screen says that this starts them.
- BR-mcp-06 templebash never shows, logs or keeps the values of environment variables, headers and other keys; only their names are shown. When a server is added, the values go only into the settings of Claude Code or Codex, where those tools need them.
- BH-mcp-07 The user can add a server by command or by web address, choosing where it applies when the tool offers that, and can remove one. Removing asks first.
- BH-mcp-08 Signing in to a server runs the tool's own sign-in; templebash never sees the password or token.
- BH-mcp-09 Codex servers can be turned on and off. For Claude Code the screen says to use `/mcp` inside Claude Code.
- BR-mcp-10 Every change shows its result: done, or the tool's own error text. A failed change is never shown as done.
- BH-mcp-11 "Find servers" opens the public MCP registry in the browser. templebash does not contact it (BR-scope-01).
