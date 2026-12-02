import React from 'react';
import { Link } from 'react-router-dom';
import { Lock } from 'lucide-react';
import { EntitlementKey, entitlementLabel } from '../../utils/plans';

/** Where the plan, its limits and usage are shown. */
export const PLAN_PAGE = '/settings#plan';

interface UpgradeHintProps {
  entitlement: EntitlementKey;
  /** Overrides the default sentence. */
  message?: string;
}

/** A locked feature: what the plan lacks, and where to see the plan. */
export const UpgradeHint: React.FC<UpgradeHintProps> = ({ entitlement, message }) => (
  <div className="alert alert-info upgrade-hint" role="note" data-entitlement={entitlement}>
    <Lock size={16} aria-hidden />{' '}
    {message ?? `${entitlementLabel(entitlement)} is not included in your plan.`}{' '}
    <Link to={PLAN_PAGE}>Upgrade your plan</Link>
  </div>
);

/** A small lock beside a nav item or button the plan does not allow. */
export const LockMark: React.FC<{ entitlement: EntitlementKey }> = ({ entitlement }) => (
  <Lock
    size={12}
    className="plan-lock"
    aria-label={`${entitlementLabel(entitlement)}: upgrade required`}
    data-testid={`plan-lock-${entitlement}`}
  />
);

/** Marks something the owner's plan suspended. */
export const SuspendedBadge: React.FC<{ title?: string }> = ({ title }) => (
  <span className="badge badge-warning" title={title ?? 'Suspended because the plan allows fewer. Upgrade or swap to restore it.'}>
    Suspended by plan
  </span>
);

/** The read-only notice for a workspace its Owner's plan suspended. */
export const SuspendedWorkspaceHint: React.FC = () => (
  <UpgradeHint
    entitlement="workspaces"
    message="This workspace is read-only because its Owner's plan allows fewer workspaces."
  />
);
