// An upgrade intent: the landing page sends visitors who want to buy a plan
// to `/?upgrade=<plan key>`. The intent is kept in sessionStorage so that it
// survives the Keycloak sign-in (or sign-up) redirects and the setup wizard,
// and is used once the dashboard has loaded the user's plan.

const KEY = 'shortas.upgradeIntent';
const PLAN_KEY = /^[a-z0-9_-]{1,50}$/;

/** Remember `?upgrade=<plan>` from `search`, if present and well-formed. */
export function captureUpgradeIntent(search: string = window.location.search): void {
  const plan = new URLSearchParams(search).get('upgrade');
  if (plan && PLAN_KEY.test(plan)) {
    sessionStorage.setItem(KEY, plan);
  }
}

/** The pending intent's plan key, without consuming it. */
export function peekUpgradeIntent(): string | null {
  return sessionStorage.getItem(KEY);
}

/** The pending intent's plan key, consumed: it is acted on at most once. */
export function takeUpgradeIntent(): string | null {
  const plan = sessionStorage.getItem(KEY);
  sessionStorage.removeItem(KEY);
  return plan;
}
