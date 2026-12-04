#!/bin/sh
# Orders the realm's user profile so the registration and profile forms ask
# for first name and last name before email, as Shortas always has.
#
# Since Keycloak 24 these forms list fields in the user profile's attribute
# order, which defaults to username, email, firstName, lastName. (The realm
# uses the email as username, so the username field itself is hidden.)
#
# Run on every Keycloak start by the realm setup container. Idempotent: it
# only moves the four built-in attributes and keeps everything else as is.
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
URL="$KEYCLOAK_URL/admin/realms/$KEYCLOAK_REALM/users/profile"

PROFILE=$(curl -sf "$URL" -H "Authorization: Bearer $TOKEN")
ORDERED=$(echo "$PROFILE" | jq -c '
  ["username", "firstName", "lastName", "email"] as $order
  | .attributes |= ([ .[] | select(.name as $n | $order | index($n)) ] | sort_by(.name as $n | $order | index($n)))
                    + [ .[] | select(.name as $n | $order | index($n) | not) ]')
if [ "$(echo "$PROFILE" | jq -c '[.attributes[].name]')" = "$(echo "$ORDERED" | jq -c '[.attributes[].name]')" ]; then
  echo "profile: user profile already ordered"
else
  curl -sf -X PUT "$URL" -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" -d "$ORDERED" >/dev/null
  echo "profile: registration asks for first and last name first"
fi
