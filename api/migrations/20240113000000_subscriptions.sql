-- Paid subscriptions (billing through Polar). One row per user who has ever
-- started a subscription; users without a row have their plan set by admins
-- only. The row mirrors the subscription that currently matters in Polar.

CREATE TABLE IF NOT EXISTS subscriptions (
    user_id VARCHAR(255) PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    provider VARCHAR(20) NOT NULL DEFAULT 'polar',
    customer_id VARCHAR(255) NOT NULL,
    subscription_id VARCHAR(255) NOT NULL,
    product_id VARCHAR(255) NOT NULL,
    -- Polar's status as reported (active, trialing, past_due, canceled, ...).
    status VARCHAR(30) NOT NULL,
    current_period_end TIMESTAMPTZ,
    cancel_at_period_end BOOLEAN NOT NULL DEFAULT FALSE,
    synced_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- The billing-sync worker re-syncs subscriptions that are not in a final state.
CREATE INDEX idx_subscriptions_status ON subscriptions(status);
