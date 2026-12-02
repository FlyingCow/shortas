import React from 'react';
import { CreditCard } from 'lucide-react';
import { useWorkspace } from '../../contexts/WorkspaceContext';
import { PlanPriceDto } from '../../services/api';
import { EntitlementKey, entitlementLabel, formatLimit } from '../../utils/plans';

const ROWS: { key: EntitlementKey; note?: string }[] = [
  { key: 'conversions' },
  { key: 'custom_domains', note: 'Shared domains do not count.' },
  { key: 'workspaces', note: 'Your personal workspace does not count.' },
  { key: 'workspace_members', note: 'Per workspace you own, pending invitations included.' },
];

export function formatPrice(price?: PlanPriceDto | null): string {
  if (!price) return 'Free';
  const amount = new Intl.NumberFormat('en-US', { style: 'currency', currency: price.currency }).format(price.amountCents / 100);
  return `${amount} / ${price.interval}`;
}

/** The signed-in user's plan: what it allows, and what is in use. */
const PlanCard: React.FC = () => {
  const { plan } = useWorkspace();

  return (
    <div className="card" id="plan" style={{ marginBottom: '1.5rem' }}>
      <div className="card-header">
        <h3 className="card-title">
          <CreditCard size={20} />
          Plan
        </h3>
        <p className="card-subtitle">
          {plan ? <><strong>{plan.plan.name}</strong> · {formatPrice(plan.plan.price)}</> : 'What your plan includes'}
        </p>
      </div>
      <div className="card-body">
        {!plan ? (
          <p className="text-sm text-muted">Your plan could not be loaded.</p>
        ) : (
          <>
            <table className="unified-table plan-table">
              <thead>
                <tr><th>Feature</th><th>Included</th><th>In use</th></tr>
              </thead>
              <tbody>
                {ROWS.map(({ key, note }) => {
                  const usage = plan.usage[key];
                  return (
                    <tr key={key} data-entitlement={key}>
                      <td>
                        {entitlementLabel(key)}
                        {note && <div className="text-sm text-muted">{note}</div>}
                      </td>
                      <td>{formatLimit(plan.entitlements.values[key])}</td>
                      <td>
                        {usage ? usage.used : '—'}
                        {!!usage?.suspended && (
                          <span className="badge badge-warning" style={{ marginLeft: '0.5rem' }}>
                            {usage.suspended} suspended
                          </span>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
            {Object.values(plan.usage).some((u) => u && u.suspended > 0) && (
              <p className="text-sm text-muted">
                Suspended items are over your plan's limits. Upgrade to restore them, or swap one for an active one where it is listed.
              </p>
            )}
            <p className="text-sm text-muted">Plan changes are made by an administrator for now.</p>
          </>
        )}
      </div>
    </div>
  );
};

export default PlanCard;
