-- Route and monthly click limits.

-- Plan suspension of routes, kept apart from the route's own status. Only
-- `main` rows carry meaning; variants follow their main route when served.
ALTER TABLE routes
    ADD COLUMN suspended_by_plan BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN plan_order TIMESTAMPTZ NOT NULL DEFAULT NOW();
UPDATE routes SET plan_order = created_at;
CREATE INDEX idx_routes_plan_order ON routes (plan_order, id) WHERE switch = 'main';

-- Seed values. Placeholders to tune before launch.
INSERT INTO plan_entitlements (plan_id, key, value) VALUES
    ('00000000-0000-0000-0000-000000000001', 'routes', '50'),
    ('00000000-0000-0000-0000-000000000001', 'monthly_clicks', '10000'),
    ('00000000-0000-0000-0000-000000000002', 'routes', '5000'),
    ('00000000-0000-0000-0000-000000000002', 'monthly_clicks', '500000')
ON CONFLICT DO NOTHING;

-- Any other plan keeps working as before: unlimited routes and clicks,
-- instead of resolving the new keys to zero.
INSERT INTO plan_entitlements (plan_id, key, value)
SELECT p.id, k.key, 'null'::jsonb
FROM plans p CROSS JOIN (VALUES ('routes'), ('monthly_clicks')) AS k(key)
ON CONFLICT DO NOTHING;
