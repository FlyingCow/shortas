import React from 'react';
import { CreditCard } from 'lucide-react';
import { useWorkspace } from '../../contexts/WorkspaceContext';
import { PlanPriceDto } from '../../services/api';
import { EntitlementKey, entitlementLabel, formatLimit, formatResetDate } from '../../utils/plans';
import PlanBilling from './PlanBilling';
import CheckoutReturn from './CheckoutReturn';

const ROWS: { key: EntitlementKey; note?: string }[] = [
  { key: 'conversions' },
  { key: 'custom_domains', note: 'Shared domains do not count.' },
  { key: 'workspaces', note: 'Your personal workspace does not count.' },
  { key: 'workspace_members', note: 'Per workspace you own, pending invitations included.' },
  { key: 'routes', note: 'Across every workspace you own, your personal one included.' },
  { key: 'monthly_clicks', note: 'Links keep working past the limit; analytics pause until the count resets.' },
  { key: 'mcp', note: 'Manage links from Claude, Cursor and other AI assistants.' },
];

function formatCount(n: number): string {
  return n.toLocaleString('en-US');
}

function formatIncluded(value: Parameters<typeof formatLimit>[0]): string {
  return typeof value === 'number' ? formatCount(value) : formatLimit(value);
}

export function formatPrice(price?: PlanPriceDto | null): string {
  if (!price) return 'No charge';
  const amount = new Intl.NumberFormat('en-US', { style: 'currency', currency: price.currency }).format(price.amountCents / 100);
  return `${amount} / ${price.interval}`;
}

/** The signed-in user's plan: what it allows, and what is in use. */
const PlanCard: React.FC = () => {
  const { plan, refreshEntitlements } = useWorkspace();

  return (
    <div className="card" id="plan" style={{ marginBottom: '1.5rem' }}>
      <div className="card-header">
        <h3 className="card-title">
          <CreditCard size={20} />
          Plan
        </h3>
        <p className="card-subtitle">
          {plan ? <><strong>{plan.plan.name}</strong> plan · {formatPrice(plan.plan.price)}</> : 'What your plan includes'}
        </p>
      </div>
      <div className="card-body">
        <CheckoutReturn onConfirmed={refreshEntitlements} />
        {!plan ? (
          <p className="text-sm text-muted">Your plan could not be loaded.</p>
        ) : (
          <>
            <table className="plan-table">
              <thead>
                <tr><th>Feature</th><th className="plan-num">Included</th><th className="plan-num">In use</th></tr>
              </thead>
              <tbody>
                {ROWS.map(({ key, note }) => {
                  const usage = plan.usage[key];
                  return (
                    <tr key={key} data-entitlement={key}>
                      <td>
                        <div className="plan-feature">{entitlementLabel(key)}</div>
                        {note && <div className="plan-note">{note}</div>}
                      </td>
                      <td className="plan-num">{formatIncluded(plan.entitlements.values[key])}</td>
                      <td className="plan-num">
                        {usage ? formatCount(usage.used) : '—'}
                        {key === 'monthly_clicks' && plan.clickUsage && (
                          <div className="plan-note">Resets {formatResetDate(plan.clickUsage.resetsAt)}</div>
                        )}
                        {!!usage?.suspended && (
                          <div><span className="badge badge-warning plan-suspended">{usage.suspended} suspended</span></div>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
            <div className="plan-footnotes">
              {Object.values(plan.usage).some((u) => u && u.suspended > 0) && (
                <p>
                  Suspended items are over your plan's limits. Upgrade to restore them, or swap one for an active one where it is listed.
                </p>
              )}
              <PlanBilling billing={plan.billing} planKey={plan.plan.key} onStale={refreshEntitlements} />
            </div>
          </>
        )}
      </div>
    </div>
  );
};

export default PlanCard;
