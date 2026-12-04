---
layout: professional-theme
title: Use Shortas from AI assistants (MCP)
---

# Use Shortas from AI assistants (MCP)

Shortas has a remote [MCP](https://modelcontextprotocol.io) server, so assistants such as Claude and Cursor can create, update, search and analyze your short links for you. Its address is:

```
https://<api-host>/mcp
```

You sign in with your Shortas account, and the assistant can then do what you can do in the dashboard, within your plan, and nothing more. It is part of the **Pro** plan: on other plans you can connect, but the assistant is told your plan does not include it.

## Connect

When you connect, your browser opens the Shortas sign-in page. After you sign in, Shortas asks whether to let the assistant "Read and change your Shortas links and see their analytics". Choose **Yes**.

**Claude.ai and Claude Desktop**: open **Settings → Connectors**, choose **Add custom connector**, give it a name such as `Shortas` and paste the address above. Then choose **Connect** to sign in. On Team and Enterprise plans, an owner may have to add the connector first.

**Cursor**: add the server to `~/.cursor/mcp.json` (or `.cursor/mcp.json` in a project) and sign in when Cursor asks:

```json
{
  "mcpServers": {
    "shortas": { "url": "https://<api-host>/mcp" }
  }
}
```

**Other clients**: any client that supports remote MCP servers over Streamable HTTP with OAuth sign-in works. It registers itself with Shortas automatically; you don't need a client ID or an API key.

Before you sign in for the first time through an assistant, open the [Shortas dashboard](https://app.shortas.space) once. It sets up your personal workspace, which the assistant uses by default.

## What it can do

| Tool | What it does |
|---|---|
| `list_workspaces` | Your workspaces, your role in each, and which is your personal one |
| `list_domains` | Verified domains you can use for new links in a workspace, including Shortas shared domains |
| `search_links` | Find links by text in the short path or destination, optionally only active or blocked ones; up to 100 per page |
| `get_link` | One link's short URL, destination, tags and status |
| `create_link` | Create a link, with a custom path or a generated one, and optional tags |
| `bulk_create_links` | Create up to 100 links at once; all are created or none |
| `update_link` | Change a link's destination or tags |
| `get_link_stats` | A link's clicks over a date range (default the last 30 days): daily series and top countries, devices and browsers |
| `get_workspace_top_links` | A workspace's most-clicked links over a date range |
| `get_conversion_summary` | Conversions and revenue for a workspace or one link; needs conversion tracking on your plan |
| `get_plan_usage` | Your plan's limits and what you use: links, clicks this month, members |
| `get_qr_code` | A download link for the QR code you saved for a link in the dashboard |

The tools act in your personal workspace unless you name another one, for example "create it in the Marketing workspace".

Some things to ask:

- "Shorten https://example.com/spring-sale on shortas.space as /spring."
- "Create short links for these 20 URLs and tag them q4-campaign."
- "Which of my links got the most clicks this month?"
- "Point /spring at https://example.com/summer-sale instead."
- "How many more links can I create on my plan?"

## Limits

- **Pro plan**: using the tools needs your own plan to include AI assistant access, even in a workspace someone else owns.
- **Plan limits apply** as in the dashboard. When a limit is reached, the assistant is told which one, the limit and your usage, so it can tell you what to upgrade.
- **Rate limit**: your assistant and your dashboard share one budget of 300 requests a minute.
- **Roles apply**: in a shared workspace, Members can read links and stats; creating and changing links needs the Owner or Admin role.
- **QR codes** are designed and saved in the dashboard. The assistant can fetch a saved QR code but cannot create one.

The assistant cannot delete links, block or unblock them, change their short path or domain, or manage domains, workspaces, members, invitations, conversions or plans. Use the dashboard for those.

## Disconnect

Remove the connector in your assistant's settings. To revoke its access on the Shortas side, open your account settings from the dashboard, go to **Applications**, and remove the assistant.
