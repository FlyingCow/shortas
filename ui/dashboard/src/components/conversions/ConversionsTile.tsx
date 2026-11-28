import React, { useEffect, useState } from 'react';
import { Link } from 'react-router-dom';
import { Target } from 'lucide-react';
import { apiService, WorkspaceConversionSummary } from '../../services/api';
import { formatChange, formatMoney, formatRate } from './analyticsFormat';
import './Conversions.css';

interface Props {
  workspaceId: string;
  /** UTC days, both included. */
  from: string;
  to: string;
  /** For the change label, such as "7d". */
  periodLabel: string;
  canManage: boolean;
}

/** Conversions across the workspace, for the main dashboard. */
const ConversionsTile: React.FC<Props> = ({ workspaceId, from, to, periodLabel, canManage }) => {
  const [data, setData] = useState<WorkspaceConversionSummary | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let current = true;
    apiService.conversions
      .workspaceSummary(workspaceId, { from, to })
      .then((d) => {
        if (!current) return;
        setData(d);
        setFailed(false);
      })
      .catch(() => current && setFailed(true));
    return () => {
      current = false;
    };
  }, [workspaceId, from, to]);

  let body: React.ReactNode;
  if (failed) {
    body = <div className="cva-empty">Conversions are unavailable right now.</div>;
  } else if (!data) {
    body = <div className="cva-empty">Loading…</div>;
  } else if (data.items.length === 0) {
    body = (
      <div className="empty-state">
        <div className="empty-state-title">No conversions yet</div>
        <div className="empty-state-description">See which links lead to sign-ups and sales.</div>
        <Link className="btn btn-sm btn-primary" to={canManage ? '/conversions/new' : '/conversions'}>
          {canManage ? 'Create a conversion' : 'View conversions'}
        </Link>
      </div>
    );
  } else {
    const { current, previous } = data;
    const change = formatChange(current.conversions, previous.conversions || null, periodLabel);
    const revenue = Object.entries(current.revenue);
    const top = [...data.items].sort((a, b) => b.summary.current.conversions - a.summary.current.conversions).slice(0, 5);
    body = (
      <>
        <div className="db-conversions-totals">
          <div>
            <div className="stats-value">{current.conversions.toLocaleString()}</div>
            <div className="stats-label">Conversions</div>
            <div className={`stats-change ${change.mod}`}>{change.text}</div>
          </div>
          {revenue.map(([currency, value]) => (
            <div key={currency}>
              <div className="stats-value">{formatMoney(value, currency)}</div>
              <div className="stats-label">Net revenue ({currency})</div>
            </div>
          ))}
        </div>
        <ul className="db-conversions-list">
          {top.map(({ conversion, summary }) => (
            <li key={conversion.id}>
              <Link to={`/conversions/${conversion.id}`}>{conversion.name}</Link>
              <span>
                {summary.current.conversions.toLocaleString()}
                <span className="cva-muted"> · {formatRate(summary.current.rate)}</span>
              </span>
            </li>
          ))}
        </ul>
      </>
    );
  }

  return (
    <section className="chart-card" aria-label="Conversions">
      <div className="chart-header">
        <h3 className="chart-title">
          <Target size={16} />
          Conversions
        </h3>
        <p className="chart-desc">
          Conversions and net revenue in this workspace. <Link to="/conversions">All conversions</Link>
        </p>
      </div>
      {body}
    </section>
  );
};

export default ConversionsTile;
