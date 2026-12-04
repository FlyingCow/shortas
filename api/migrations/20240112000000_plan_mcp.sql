-- Access to the remote MCP server (Shortas from AI assistants): Pro only.
-- Plans without a value resolve the flag to off.
INSERT INTO plan_entitlements (plan_id, key, value) VALUES
    ('00000000-0000-0000-0000-000000000001', 'mcp', 'false'),
    ('00000000-0000-0000-0000-000000000002', 'mcp', 'true')
ON CONFLICT DO NOTHING;
