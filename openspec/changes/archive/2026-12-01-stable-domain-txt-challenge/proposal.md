# Proposal

## Why

Domain ownership is checked by comparing a TXT record with the domain's ID, and the ID is new every time a domain is added. Re-adding a domain, which happens on every fresh test deployment, means editing DNS again and waiting for it to propagate, so custom domains can't be tested in practice. The value should depend on things that persist across re-adds and redeploys: the domain name and the owner's email.

## What Changes

- **BREAKING** The expected TXT value is no longer the domain ID. When a domain is created it is set to `shortas-verify=` followed by 32 hex characters of HMAC-SHA256 over the normalized name and the owner's email, keyed with a server secret. The value is stored on the domain and never recomputed. The email itself is not stored.
- The API service computes the value, stores it on the domain, sends it to domain-verifier when it registers the domain, and returns it in the domain response.
- Domain-verifier compares the TXT record with the stored value instead of the domain ID.
- The dashboard shows and copies the stored value instead of the domain ID.
- New required setting for the API service: the TXT secret. Deployments must keep it the same across redeploys.
- Configured shared domains (the `shared_domains.names` setting, for example `shortas.space`) are marked verified without DNS checks or a challenge value. `api` tells domain-verifier which domains these are, replacing the verifier's hardcoded `shortas.space`, so every configured shared domain gets a certificate and not only that one.
- **BREAKING** (API only) Users can no longer make a domain shared. The domain create and update requests ignore `is_shared`, so shared domains come only from the administrators' setting. The dashboard never sends this field.
- The existing A/AAAA checks, the order of checks and the failure reasons are written down as requirements. Their behavior does not change.
- No migration: domains created before this change fail the TXT check until they are re-added.

Out of scope: requiring a verified email before a domain can be added (see design, Risks), rotating the TXT secret, and IDN/punycode normalization.

## Capabilities

### New Capabilities

- `custom-domain-verification`: proving ownership of a custom domain and checking that it points at the service. Covers the TXT challenge value, the A/AAAA checks, verification results and rechecking.

### Modified Capabilities

_None._ `custom-domain-tls` covers certificate selection only and does not change.

## Impact

- `api`: domain creation, shared-domain seeding, the domain entity and DTOs (create and update stop accepting `is_shared`), a Postgres migration adding the stored value to `route_domains`, a new settings entry, and the outbox `VerifyDomain` registration payload.
- `workers/domain-verifier`: the create request and domain model (MongoDB and DynamoDB stores), the TXT comparison and the removal of the hardcoded default domain in `dns/verifier.rs`, and a new `shared_domain` reason.
- `ui/dashboard`: `Domains.tsx` and the `DomainDto` type in `services/api.ts`.
- Infra: the secret in `infra/hetzner-budget`, `infra/hetzner` and the AWS Terraform environments.
