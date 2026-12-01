-- TXT challenge value proving ownership of a custom domain. Computed once
-- when the domain is created, from its name and the owner's email (keyed
-- with a server secret), and never recomputed. NULL for shared domains and
-- for domains created before this column existed.
ALTER TABLE route_domains
    ADD COLUMN IF NOT EXISTS txt_challenge_value TEXT;
