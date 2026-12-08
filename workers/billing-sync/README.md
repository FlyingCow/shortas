# billing-sync

Re-syncs open Polar subscriptions (any status but `canceled`, `unpaid` or `incomplete_expired`) once a day, in case `api` missed a webhook. It uses `api`'s billing service as a library, so its sync matches the webhook's exactly: it reads the user's subscriptions from Polar, stores the current one, and moves the user to the linked plan or back to the default one.

When billing isn't configured (no `billing.polar` access token), it logs that and exits successfully. Run it with `restart: on-failure` so that exit isn't restarted.

```bash
cargo run -p billing-sync -- --once        # one pass, then exit
```

| Setting | Default | |
|---|---|---|
| `BILLING_SYNC_INTERVAL_SECS` | `86400` | Time between passes, at least 60 |
| `database`, `billing.polar` | | As in `api` (see `api/README.md`, Billing) |

Running more than one instance is harmless, because each sync is idempotent.
