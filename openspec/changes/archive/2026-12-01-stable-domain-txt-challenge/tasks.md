# Tasks

## 1. Challenge value in `api`

- [x] 1.1 Add a domain-name normalizer (lowercase, remove one trailing dot) and a challenge-value function (`shortas-verify=` + first 32 hex chars of HMAC-SHA256 over `<name>:<email>`, email trimmed and lowercased) (D4, D5); verify unit tests: the same inputs give the same value, a different email or secret gives a different value, the format is 47 chars matching `^shortas-verify=[0-9a-f]{32}$`, and `Go.Example.com.` normalizes to `go.example.com`
- [x] 1.2 Add required setting `domain_verifier.txt_secret` (`APP__DOMAIN_VERIFIER__TXT_SECRET`) and refuse to start when it is empty (D6); set a development value in `api/config/development.toml` and `api/docker-compose.yml`; verify a settings test fails on an empty secret and passes with one set
- [x] 1.3 Add migration `api/migrations/<timestamp>_domain_txt_challenge.sql` adding nullable `txt_challenge_value` to `route_domains`; map it in the entity and `domain_repo.rs` (insert, update, row mapping) (D2); verify `sqlx migrate run` on a fresh database and a repository test that round-trips the value
- [x] 1.4 In `create_domain`: normalize the name before the duplicate check; reject with a validation error when the token has no email; compute and store the challenge value; never store the email (D2, D5); verify controller tests: no email gives 400 and no row, `Shortas.Space.` is rejected as a duplicate when `shortas.space` exists, and the stored value matches 1.1 for the token's email
- [x] 1.5 Expose `txt_challenge_value` (omitted when NULL) in `DomainDto`; verify a DTO test for both cases and that the OpenAPI schema includes the field

## 2. Shared domains only from configuration in `api`

- [x] 2.1 Remove `is_shared` from `CreateDomainDto` and `UpdateDomainDto`, so a sent value is ignored (D7); verify tests: creating with `"is_shared": true` gives an unshared domain owned by the caller, and updating with `"is_shared": true` leaves the domain unshared
- [x] 2.2 Normalize configured names in `seed_shared_domains` (D5, D8) and store no challenge value; verify the existing seeding tests still pass, plus a new one where `Shortas.Space.` in config seeds `shortas.space`
- [x] 2.3 Send `txt_challenge_value` and `skip_dns_checks = is_shared` in the outbox `VerifyDomain` registration (`process_verify_domain`, `DomainVerifierClient::register_domain`) (D3, D8); verify a client test asserts both fields in the request body for a user domain and for a shared domain

## 3. domain-verifier

- [x] 3.1 Accept `txt_challenge_value` (optional) and `skip_dns_checks` (default false) in the create request, and store both on `Domain` in the in-memory, MongoDB and DynamoDB stores; verify store round-trip tests for each backend that has tests, and a deserialization test for a request without the new fields
- [x] 3.2 Compare the TXT record with the stored `txt_challenge_value` instead of `domain.id`; a missing value gives `txt_record_mismatch` with no fallback to the ID (D9); verify unit tests for match, one match among several records, mismatch, missing value, and the ID used as the TXT value giving `txt_record_mismatch`
- [x] 3.3 Replace the hardcoded `DEFAULT_DOMAIN` with `skip_dns_checks`: such domains return `Verified` with new reason `shared_domain` and make no lookups (D8); verify tests: a skip domain with any name is verified with `shared_domain`, and `shortas.space` without the flag goes through the normal checks
- [x] 3.4 Add tests that lock in the existing A/AAAA behavior from the spec (one allowed address among others passes; no A records gives `a_record_missing`; only other addresses gives `a_record_invalid`; AAAA skipped when IPv6 is not configured; no AAAA records pass; only other IPv6 addresses gives `aaaa_record_invalid`; check order stops at the first failure); verify `cargo test -p domain-verifier` passes

## 4. Dashboard

- [x] 4.1 Add `txtChallengeValue?: string` to `DomainDto` in `services/api.ts`; in `Domains.tsx`, show and copy it instead of `domain.id`. When it is missing, show "Remove and re-add this domain to get its verification record" with no copy button. Hide TXT instructions for shared domains. Map the `shared_domain` reason in `formatVerificationReason`. Verify `Domains.test.tsx` covers the copied value, the missing-value message and a shared domain, and `npm test` passes

## 5. Infra and docs

- [x] 5.1 Wire `APP__DOMAIN_VERIFIER__TXT_SECRET` into the `api` service in `infra/hetzner-budget/docker-compose.yml` and `infra/hetzner/docker-compose.app.yml` from `.env`, adding it to the example env files and README with a note that it must stay the same across deploys; verify `docker compose config` renders the variable
- [x] 5.2 Wire the secret into the `api` task definition in the AWS Terraform environments (dev, budget, prod) from Secrets Manager, following the existing `valueFrom` pattern; verify `terraform validate` in each environment
- [x] 5.3 Update `docs/architecture/index.md` and `docs/development/index.md`: the TXT value format, where it is computed, the secret, and shared domains coming only from `shared_domains.names`; verify no doc still says the TXT value is the domain ID (`grep -rn "domain id" docs` shows no TXT-related hits)

## 6. Removing and re-adding domains

- [x] 6.1 Queue a `RemoveDomainVerification` outbox message when a domain is deleted, and process it with `DELETE /v1/domains/{id}` on domain-verifier, treating 404 as done (D9); verify client tests for 204 and 404, an outbox entity test for the message, and that `delete_domain` queues it
- [x] 6.2 In domain-verifier's create endpoint, replace a record with the same name and owner: same ID updates the value and flag, keeps status and schedules a check (200); a different ID replaces the record as pending (201) (D10); verify handler tests for new, same-ID and different-ID registrations

## 7. Integration

- [x] 7.1 End to end on the local stack: add a domain, set the TXT record from the dashboard (or a local DNS override), and see it verified; delete it, re-add it with the same user, and confirm the dashboard shows the same value and verification passes without changing DNS
- [x] 7.2 On a fresh stack with a second shared domain added to `shared_domains.names`: confirm both shared domains are verified with `shared_domain` with no DNS records, and that Cert Bot receives a verified state message for each
