// Plans and entitlements, as the dashboard sees them. The API is the only
// place they are enforced: these helpers only decide what to show as locked.

export type EntitlementKey = 'conversions' | 'custom_domains' | 'workspaces' | 'workspace_members';

/** true/false for flags; a count, or null for unlimited, for limits. */
export type EntitlementValue = boolean | number | null;

export type EntitlementValues = Partial<Record<EntitlementKey, EntitlementValue>>;

/** Sent with a 402 `UPGRADE_REQUIRED` error. */
export interface EntitlementDenial {
  key: EntitlementKey | string;
  value: EntitlementValue;
  usage?: number;
}

export const UPGRADE_REQUIRED_CODE = 'UPGRADE_REQUIRED';

/** Dispatched on `window` whenever the API refuses an action for the plan. */
export const UPGRADE_REQUIRED_EVENT = 'shortas:upgrade-required';

const LABELS: Record<EntitlementKey, string> = {
  conversions: 'Conversion tracking',
  custom_domains: 'Custom domains',
  workspaces: 'Workspaces',
  workspace_members: 'Workspace members',
};

export function entitlementLabel(key: string): string {
  return LABELS[key as EntitlementKey] ?? key.replace(/_/g, ' ');
}

/** Whether a flag is on, or a limit is above zero. Missing keys are off. */
export function isEnabled(values: EntitlementValues | undefined, key: EntitlementKey): boolean {
  const value = values?.[key];
  if (typeof value === 'boolean') return value;
  if (value === null) return true;
  return typeof value === 'number' && value > 0;
}

/** Whether one more fits beside `used`. Missing keys allow nothing. */
export function hasRoom(values: EntitlementValues | undefined, key: EntitlementKey, used: number): boolean {
  const value = values?.[key];
  if (value === null) return true;
  if (typeof value === 'number') return used < value;
  return value === true;
}

export function formatLimit(value: EntitlementValue | undefined): string {
  if (value === null) return 'Unlimited';
  if (typeof value === 'boolean') return value ? 'Included' : 'Not included';
  return value === undefined ? 'Not included' : String(value);
}

/** The hint shown when the plan refuses something. */
export function upgradeMessage(denial: EntitlementDenial): string {
  const label = entitlementLabel(denial.key);
  if (typeof denial.value === 'number' && denial.usage !== undefined) {
    return `${label}: your plan allows ${denial.value} and ${denial.usage} are in use. Upgrade your plan to add more.`;
  }
  return `${label} is not included in your plan. Upgrade your plan to use it.`;
}

/** The denial carried by an axios error, if the API refused for the plan. */
export function denialOf(err: any): EntitlementDenial | undefined {
  const data = err?.response?.data;
  if (err?.response?.status === 402 && data?.code === UPGRADE_REQUIRED_CODE && data.entitlement) {
    return data.entitlement as EntitlementDenial;
  }
  return undefined;
}

export function onUpgradeRequired(listener: (denial: EntitlementDenial) => void): () => void {
  const handler = (e: Event) => listener((e as CustomEvent<EntitlementDenial>).detail);
  window.addEventListener(UPGRADE_REQUIRED_EVENT, handler);
  return () => window.removeEventListener(UPGRADE_REQUIRED_EVENT, handler);
}
