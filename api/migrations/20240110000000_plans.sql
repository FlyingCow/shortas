-- User plans: what each user is entitled to, and per-user overrides.

CREATE TABLE IF NOT EXISTS plans (
    id UUID PRIMARY KEY,
    key VARCHAR(50) NOT NULL UNIQUE,
    name VARCHAR(100) NOT NULL,
    -- Informational only: nothing is charged.
    price_cents BIGINT CHECK (price_cents >= 0),
    currency CHAR(3),
    billing_interval VARCHAR(10) CHECK (billing_interval IN ('month', 'year')),
    is_default BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK ((price_cents IS NULL) = (currency IS NULL)),
    CHECK ((price_cents IS NULL) = (billing_interval IS NULL))
);

-- At most one default plan.
CREATE UNIQUE INDEX idx_plans_single_default ON plans (is_default) WHERE is_default;

-- A plan's value for each entitlement key. JSON: true/false for flags, a
-- non-negative number or null (unlimited) for limits. A key with no row takes
-- its most restrictive value.
CREATE TABLE IF NOT EXISTS plan_entitlements (
    plan_id UUID NOT NULL REFERENCES plans(id) ON DELETE CASCADE,
    key VARCHAR(50) NOT NULL,
    value JSONB NOT NULL,
    PRIMARY KEY (plan_id, key)
);

-- Per-user overrides: replace the plan's value for one key.
CREATE TABLE IF NOT EXISTS user_entitlement_grants (
    user_id VARCHAR(255) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    key VARCHAR(50) NOT NULL,
    value JSONB NOT NULL,
    created_by VARCHAR(255) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (user_id, key)
);

-- Seed plans. Values are placeholders to tune before launch.
INSERT INTO plans (id, key, name, is_default)
VALUES ('00000000-0000-0000-0000-000000000001', 'free', 'Free', TRUE)
ON CONFLICT (key) DO NOTHING;

INSERT INTO plans (id, key, name, price_cents, currency, billing_interval)
VALUES ('00000000-0000-0000-0000-000000000002', 'pro', 'Pro', 900, 'EUR', 'month')
ON CONFLICT (key) DO NOTHING;

INSERT INTO plan_entitlements (plan_id, key, value) VALUES
    ('00000000-0000-0000-0000-000000000001', 'conversions', 'false'),
    ('00000000-0000-0000-0000-000000000001', 'custom_domains', '1'),
    ('00000000-0000-0000-0000-000000000001', 'workspaces', '1'),
    ('00000000-0000-0000-0000-000000000001', 'workspace_members', '2'),
    ('00000000-0000-0000-0000-000000000002', 'conversions', 'true'),
    ('00000000-0000-0000-0000-000000000002', 'custom_domains', '10'),
    ('00000000-0000-0000-0000-000000000002', 'workspaces', '10'),
    ('00000000-0000-0000-0000-000000000002', 'workspace_members', '20')
ON CONFLICT DO NOTHING;

-- Every user is on a plan. Rows from before this migration go to the default.
ALTER TABLE users ADD COLUMN plan_id UUID REFERENCES plans(id);
UPDATE users SET plan_id = (SELECT id FROM plans WHERE is_default);
ALTER TABLE users ALTER COLUMN plan_id SET NOT NULL;
CREATE INDEX idx_users_plan ON users(plan_id);

-- Plan suspension, kept apart from any state the user sets. `plan_order`
-- decides which resources stay active when over a limit (lowest first); it
-- starts as the creation time and owners swap it to choose.
ALTER TABLE route_domains
    ADD COLUMN suspended_by_plan BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN plan_order TIMESTAMPTZ NOT NULL DEFAULT NOW();
UPDATE route_domains SET plan_order = created_at;

ALTER TABLE workspaces
    ADD COLUMN suspended_by_plan BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN plan_order TIMESTAMPTZ NOT NULL DEFAULT NOW();
UPDATE workspaces SET plan_order = created_at;

ALTER TABLE user_workspaces
    ADD COLUMN suspended_by_plan BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN plan_order TIMESTAMPTZ NOT NULL DEFAULT NOW();
UPDATE user_workspaces SET plan_order = joined_at;

-- Conversions are gated by a flag, not a count, so they need no order.
ALTER TABLE conversions
    ADD COLUMN suspended_by_plan BOOLEAN NOT NULL DEFAULT FALSE;
