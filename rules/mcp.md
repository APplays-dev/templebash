Rev: 3 | Updated: 2026-12-30

# MCP servers (U-32, U-33, U-37, U-44 to U-47)

- BH-mcp-01 `/mcp` opens a list of agents. Picking one shows that agent's MCP servers and the actions for them; `/mcp <agent>` goes straight there. Servers of different agents are never mixed in one list. (U-44)
- BH-mcp-02 They open in the view they were typed in, under BH-plug-09, BH-plug-10 and BR-plug-11.
- BR-mcp-03 An agent other than Claude Code appears only when the user has installed it (rules/agents.md).
- BR-mcp-04 The list comes from the tools' saved settings. Showing it starts and contacts no server.
- BH-mcp-05 "Check" connects to the servers through the tool itself and shows each one's result. The screen says that this starts them.
- BR-mcp-06 templebash never shows, logs or keeps the values of environment variables, headers and other keys; only their names are shown. When a server is added, the values go only into the settings of the agents the user ticked, where those agents need them.
- BH-mcp-07 The user can add a server by command or by web address, choosing where it applies when the tool offers that, and can remove one. Removing asks first.
- BH-mcp-08 Signing in to a server runs the tool's own sign-in; templebash never sees the password or token.
- BH-mcp-09 Codex servers can be turned on and off. For Claude Code the screen says to use `/mcp` inside Claude Code.
- BR-mcp-10 Every change shows its result: done, or the tool's own error text. A failed change is never shown as done.
- BH-mcp-11 "Find servers" opens the public MCP registry in the browser. templebash does not contact it (BR-scope-01).
- BH-mcp-12 Adding a server first shows the installed agents; the user moves through them and ticks one or more. The same server is then added to each. (U-45)
- BH-mcp-13 A server can be added by pasting JSON: the common `mcpServers` form, the `servers` form, or one server's own object. It fills in the normal form, which the user reviews before anything is saved. Several servers in one paste are reviewed one after the other. (U-46)
- BR-mcp-14 Pasted JSON is not shown with its secret values, not logged and not kept. JSON that cannot be read says what is wrong and changes nothing.
- BR-mcp-15 If a ticked agent cannot hold a server of that kind, the review says so before saving. ASSUMED 2026-12-30
- BR-mcp-16 When an agent's settings file is edited directly, everything else in it stays as it was; a file that cannot be read is left untouched and the error is shown.
- BR-mcp-17 When a change covers several agents, each agent's own result is shown, as in BR-plug-20.
