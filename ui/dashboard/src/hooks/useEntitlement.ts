import { useWorkspace } from '../contexts/WorkspaceContext';
import { EntitlementKey, EntitlementValue, hasRoom, isEnabled } from '../utils/plans';

export interface EntitlementState {
  /** Whether the entitlements are known yet. */
  loaded: boolean;
  value: EntitlementValue | undefined;
  /** Shown as locked, with an upgrade hint. Never true before loading. */
  locked: boolean;
  /** For limits with known usage: whether one more fits. */
  hasRoom: boolean;
  used?: number;
}

/**
 * What the plan allows for `key`, for display. Workspace-scoped keys
 * (`conversions`, `workspace_members`) use the current workspace's Owner's
 * plan; the others use the signed-in user's own plan, since a domain or a
 * new workspace belongs to the user who creates it.
 */
export function useEntitlement(key: EntitlementKey): EntitlementState {
  const { entitlements, plan } = useWorkspace();
  const workspaceScoped = key === 'conversions' || key === 'workspace_members';
  const values = workspaceScoped ? entitlements?.entitlements.values : plan?.entitlements.values;
  if (!values) {
    return { loaded: false, value: undefined, locked: false, hasRoom: true };
  }
  const used = key === 'workspace_members' ? entitlements?.memberUsage.used : plan?.usage[key]?.used;
  const room = used === undefined ? isEnabled(values, key) : hasRoom(values, key, used);
  return {
    loaded: true,
    value: values[key],
    locked: used === undefined ? !isEnabled(values, key) : !room,
    hasRoom: room,
    used,
  };
}

/** Whether the current workspace is read-only because of its Owner's plan. */
export function useWorkspaceSuspended(): boolean {
  const { entitlements } = useWorkspace();
  return entitlements?.suspended ?? false;
}
