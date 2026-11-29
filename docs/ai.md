# Automation

Use `erlu-dfd actions` to inspect the command schemas and `erlu-dfd schema` for the document schema. Start with `document_state` and pass its revision as `expected_revision` when editing. Use `document_open` with JSON text, and `document_serialize` to get the current file contents.

Start a stdio MCP process with `erlu-dfd mcp --headless [model.dfd]`. For an open desktop window, start `erlu-dfd --mcp [model.dfd]` and copy the connection configuration from **AI**. The desktop endpoint is `http://127.0.0.1:38480/mcp` and requires the token shown in the application.

In the browser, enable access in **AI** and enter the exact origin of the embedding page or extension. Use the [JavaScript SDK](../web/sdk/erlu-agent.js) or open `sdk/example.html` in the built site. Agent access is scoped to the tab.
