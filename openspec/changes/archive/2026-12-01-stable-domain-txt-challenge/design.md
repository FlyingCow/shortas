# Design

## Context

See proposal.md for motivation. Constraints found in the code:

- `api` owns domains (Postgres `route_domains`). `create_domain` writes the row and queues an outbox `VerifyDomain` message. The outbox processor reads the row and calls domain-verifier's create endpoint with `id`, `name` and `owner_id`, then triggers a check.
- Domain-verifier keeps its own copy of each domain (MongoDB or DynamoDB) and in `dns/verifier.rs` compares the TXT record with `domain.id`.
- The dashboard copies `domain.id` as the TXT value (`Domains.tsx`), and gets the record name prefix from `GET /domains/dns-config`, which `api` passes through from domain-verifier.
- `owner_id` is the Keycloak `sub`. On the budget Hetzner host Keycloak starts from an empty database, and `realm-export.json` creates users without a fixed `id`, so `sub` changes on every fresh deployment. The email stays the same.
- The auth middleware in `api` exposes `email: Option<String>` and `email_verified` from the token.
- Domains cannot be renamed: `UpdateDomainDto` has no name field.
- `api` does not normalize names. Domain-verifier lowercases on create. The duplicate-name check in `api` compares names case-insensitively, but not trailing dots.
- Shared domains: on startup `seed_shared_domains` creates a `route_domains` row for each name in `shared_domains.names` (owner `__system__`, `is_shared`, status `Verified`, reason `shared_domain`) and queues the same `VerifyDomain` registration. Domain-verifier skips DNS only for a hardcoded `DEFAULT_DOMAIN = "shortas.space"`. Any other configured shared domain goes through the DNS checks, fails, and Cert Bot never issues its certificate. Seeded rows have no owner email, so under this change they would have no challenge value.

## Goals / Non-Goals

**Goals:** a TXT value that stays the same across re-adds and fresh deployments for the same email, different for different emails, and not revealing the email.

**Non-Goals:** changes to the A/AAAA logic (only written down in the spec), backfilling old domains, a verified-email requirement, secret rotation.

## Decisions

### D1. Key on the owner's email, not `owner_id`
`sub` changes on every fresh test deployment (see Context), which brings the original problem back. The email is the identity that stays the same across rebuilds. Alternative: pin user IDs in the realm import. That only helps the imported test user, not accounts registered on the host.

### D2. Store the value; don't store the email
Compute the value once in `create_domain` and store it in a new `route_domains` column, `txt_challenge_value`. The email is used for the calculation and discarded. Alternatives:
- Store `owner_email` and recompute on every check. That puts personal data in two stores, ties every check to the secret, and breaks verified domains when the email or secret changes.
- Recompute from the user's current email. Changing your email would then fail every verified domain at its next check.

Because the stored value is fixed, the formula or the secret can change later without migrating anything.

### D3. `api` computes the value; domain-verifier only compares
`api` already has the email and the domain row, and is where the dashboard reads domains from, so the secret lives only there. The outbox registration adds `txt_challenge_value` to domain-verifier's create request. Domain-verifier stores it and compares the TXT record with it. Alternative: compute in domain-verifier. That would mean passing the email across services and returning the value to `api` for the dashboard.

### D4. Format
`shortas-verify=` + `hex(HMAC-SHA256(secret, "<normalized name>:<email>"))[..32]`. 128 bits is plenty for a value that is only compared with what's in DNS. The prefix lets people recognize the record among other TXT records. The email is used exactly as it appears in the token, trimmed and lowercased; it is not normalized further.

HMAC with a secret rather than a plain hash: TXT records are public, and with a plain hash anyone could test a list of emails against the record to find a domain's owner.

### D5. Normalization in `api`
`create_domain` lowercases the name and removes one trailing dot before the duplicate-name check, the hash and storage. Doing it in `api`, where domains are created, means the stored name, the hash and DNS lookups all use the same string. The existing lowercasing in domain-verifier becomes a no-op and is kept.

### D6. Settings
New `api` setting `domain_verifier.txt_secret` (`APP__DOMAIN_VERIFIER__TXT_SECRET`). It is required, and `api` refuses to start if it is empty, so a deployment can't silently produce a value that changes on every deploy. Domain-verifier needs no new setting.

### D7. Only administrators create shared domains
Shared domains are the defaults offered to users who have no custom domain. Administrators set them in `shared_domains.names`, and `seed_shared_domains` creates them at startup, owned by `__system__`. Today the API also lets any user set `is_shared` through `CreateDomainDto` and `UpdateDomainDto`. The dashboard never sends it, but a direct API call can, which makes the domain usable by every user and lists it in `/domains/shared`. This change removes `is_shared` from both DTOs. Requests that still send it are deserialized as before: the field is ignored, the domain is created unshared, and an existing domain's sharing is unchanged. Seeding becomes the only code that sets `is_shared`.

Alternative: return 400 when `is_shared` is sent. Rejected: the dashboard never sends it, so this only affects direct API callers, and ignoring it is consistent with other unknown fields.

### D8. Shared domains flagged by `api`, not hardcoded in the verifier
With D7, `is_shared` reliably means "created from the administrators' list". The outbox registration sends `skip_dns_checks = is_shared`. Domain-verifier stores it and, for such a domain, returns `Verified` with a new reason `shared_domain` without any lookups. The hardcoded `DEFAULT_DOMAIN` is removed. `shared_domains.names` becomes the only list, so adding a name there is enough for its certificate to be issued. Seeding normalizes names the same way as `create_domain` (D5) and stores no challenge value.

Alternative: a shared-domain list in domain-verifier's config. That duplicates the setting across two services and lets them disagree. Trusting the flag is safe because domain-verifier's API is internal only and only `api` sets it.

Removing a name from the setting leaves its row shared and its checks skipped. That's today's seeding behavior and is unchanged here. The dashboard shows no TXT instructions for shared domains.

### D9. Removal reaches domain-verifier
`delete_domain` in `api` queues a new outbox message, `RemoveDomainVerification`, after the row is deleted. The outbox processor calls domain-verifier's existing `DELETE /v1/domains/{id}` and treats 404 as done. Until now removal never reached domain-verifier: it kept checking deleted domains and publishing their state, and its leftover record made re-registration of the same name and owner return 409, so a re-added domain was never registered under its new ID and stayed pending. Found in the end-to-end check.

### D10. Registration replaces a record with the same name and owner
domain-verifier's create endpoint no longer answers 409 when it holds a domain with the same name and owner:
- same ID: update `txt_challenge_value` and `skip_dns_checks`, keep status, schedule a check now, return 200;
- different ID: delete the old record and store the new one as pending, return 201.

This heals leftovers from removals made before D9, and records kept across an upgrade, such as shared domains registered before `skip_dns_checks` existed (they are re-registered at every `api` start). Alternative: a one-off migration of verifier data. Rejected: D10 covers both cases with no manual step, and only `api` can register domains.

### D11. Rows without a value
Domain-verifier treats a domain with no stored value as `txt_record_mismatch` and never falls back to the ID. `api` rows created before the migration get a NULL value, and the dashboard tells the user to remove and re-add the domain. No backfill: there are no domains to keep working (user's decision).

## Risks / Trade-offs

- [Without a verified-email check, someone who registers with another person's email gets that person's TXT value, and can claim a domain they deleted while its TXT record is still in DNS] → Accepted while in development (user's decision). Before production, reject domain creation when `email_verified` is false. `api` already has that flag from the token.
- [Losing or changing the secret changes the value for every new domain] → The secret goes in each host's `.env` or secret store, kept alongside other long-lived secrets, never generated during deploy. Existing domains are unaffected (D2).
- [A user who changes their email and re-adds a domain gets a new value] → Expected and documented: the value depends on the email used when the domain was added.

## Migration Plan

1. Add the setting to every environment's secrets: budget Hetzner `.env`, Hetzner compose, AWS Terraform.
2. Deploy domain-verifier and `api` together. The create request gains a field, and an old verifier would ignore it and compare against the ID.
3. Re-add any domains created before this change, and update their TXT records once.

Rollback: redeploy both previous versions. Domains created in between fail verification under the old code until their TXT record is set back to the ID.
