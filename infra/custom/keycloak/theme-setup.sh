#!/bin/sh
# Points the Keycloak admin console at the Shortas admin theme, for the
# Shortas realm and for the master realm operators sign in to. Also makes the
# account console show the user's email (their username) in its top-right
# user menu instead of their first and last name.
#
# realm-export.json sets adminTheme for new environments, but --import-realm
# never updates a realm that already exists, and the export doesn't cover
# master. Hence this script.
#
# Run on every Keycloak start by the realm setup container. Idempotent: it
# only writes what isn't set yet.
#
# Needs: sh, curl, jq. Environment: KEYCLOAK_URL, KEYCLOAK_REALM, and TOKEN
# (an admin access token) or KEYCLOAK_ADMIN_USER / KEYCLOAK_ADMIN_PASSWORD.
set -eu

: "${KEYCLOAK_URL:?}" "${KEYCLOAK_REALM:?}"
if [ -z "${TOKEN:-}" ]; then
  TOKEN=$(curl -sf -d client_id=admin-cli -d grant_type=password \
    --data-urlencode "username=${KEYCLOAK_ADMIN_USER:?}" --data-urlencode "password=${KEYCLOAK_ADMIN_PASSWORD:?}" \
    "$KEYCLOAK_URL/realms/master/protocol/openid-connect/token" | jq -r .access_token)
fi

THEME=shortas
for REALM in master "$KEYCLOAK_REALM"; do
  URL="$KEYCLOAK_URL/admin/realms/$REALM"
  CURRENT=$(curl -sf "$URL" -H "Authorization: Bearer $TOKEN" | jq -r '.adminTheme // ""')
  if [ "$CURRENT" = "$THEME" ]; then
    echo "theme: $REALM admin console already uses the $THEME theme"
  else
    curl -sf -X PUT "$URL" -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
      -d "{\"adminTheme\":\"$THEME\"}" >/dev/null
    echo "theme: $REALM admin console now uses the $THEME theme"
  fi
done

# Account console user menu: the console names the user from its own token,
# as "given_name family_name" when both are there, else preferred_username,
# which is the email in this realm (registrationEmailAsUsername). Its client
# loses the default "profile" scope, which carries the name claims, and gets
# its own preferred_username mapper instead. The console's pages read profile
# data from the account API, not the token, so only the menu changes.
ADMIN="$KEYCLOAK_URL/admin/realms/$KEYCLOAK_REALM"
auth() { curl -sf -H "Authorization: Bearer $TOKEN" "$@"; }
CLIENT=$(auth "$ADMIN/clients?clientId=account-console" | jq -r '.[0].id // ""')
if [ -z "$CLIENT" ]; then
  echo "theme: no account-console client in $KEYCLOAK_REALM, skipping its user menu"
  exit 0
fi
PROFILE=$(auth "$ADMIN/clients/$CLIENT/default-client-scopes" | jq -r '.[] | select(.name == "profile") | .id')
if [ -n "$PROFILE" ]; then
  auth -X DELETE "$ADMIN/clients/$CLIENT/default-client-scopes/$PROFILE" >/dev/null
fi
if ! auth "$ADMIN/clients/$CLIENT/protocol-mappers/models" | jq -e '.[] | select(.name == "username")' >/dev/null; then
  auth -X POST "$ADMIN/clients/$CLIENT/protocol-mappers/models" -H "Content-Type: application/json" \
    -d '{"name":"username","protocol":"openid-connect","protocolMapper":"oidc-usermodel-attribute-mapper","config":{"user.attribute":"username","claim.name":"preferred_username","jsonType.label":"String","id.token.claim":"true","access.token.claim":"true","userinfo.token.claim":"true","introspection.token.claim":"true"}}' >/dev/null
fi
echo "theme: $KEYCLOAK_REALM account console user menu shows the email"
