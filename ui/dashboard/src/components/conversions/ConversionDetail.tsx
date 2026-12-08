import React, { useCallback, useEffect, useState } from 'react';
import { Link, Navigate, useNavigate, useParams } from 'react-router-dom';
import { apiService, ConversionDomainDto, ConversionDto } from '../../services/api';
import LoadingSpinner from '../LoadingSpinner';
import { ACTIVATING_POLL_MS } from './ConversionList';
import ConversionAnalytics from './ConversionAnalytics';
import { ConversionPageProps } from './Conversions';
import EventLog from './EventLog';
import InstallView from './InstallView';
import LifecycleActions from './LifecycleActions';
import StatusBadge from './StatusBadge';
import { errorMessage } from './validation';
import { AnalyticsPausedPanel, SuspendedBadge, SuspendedWorkspaceHint, UpgradeHint } from '../plans/PlanHints';
import { useAnalyticsPaused } from '../../hooks/useAnalyticsPaused';

export type Tab = 'analytics' | 'install' | 'events';
const TAB_LABELS: Record<Tab, string> = { analytics: 'Analytics', install: 'Install', events: 'Events' };
const isTab = (t: string | undefined): t is Tab => !!t && t in TAB_LABELS;

const ConversionDetail: React.FC<ConversionPageProps> = ({ workspaceId, canManage, entitled = true, suspended = false }) => {
  const { id = '', tab } = useParams<{ id: string; tab?: string }>();
  // Analytics and the event log pause while the Owner is over their click limit.
  const analyticsPaused = useAnalyticsPaused();
  const navigate = useNavigate();
  const [conversion, setConversion] = useState<ConversionDto | null>(null);
  const [domains, setDomains] = useState<ConversionDomainDto[]>([]);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      setConversion(await apiService.conversions.get(workspaceId, id));
      setError(null);
    } catch (err) {
      setError(errorMessage(err, 'Failed to load the conversion.'));
    }
  }, [workspaceId, id]);

  useEffect(() => {
    load();
    apiService.conversions
      .domains(workspaceId)
      .then(setDomains)
      .catch((err) => console.error('Failed to load domains:', err));
  }, [load, workspaceId]);

  const activating = conversion?.status === 'Activating';
  useEffect(() => {
    if (!activating) return;
    const timer = setInterval(load, ACTIVATING_POLL_MS);
    return () => clearInterval(timer);
  }, [activating, load]);

  // The tab lives in the URL, so it survives reload and Back and can be linked to.
  if (tab !== undefined && !isTab(tab)) {
    return <Navigate to={`/conversions/${id}`} replace />;
  }
  const setTab = (t: Tab) => navigate(`/conversions/${id}/${t}`);

  if (!conversion) {
    return error ? <div className="container"><div className="alert alert-error">{error}</div></div> : <div className="container"><LoadingSpinner message="Loading conversion..." /></div>;
  }

  const domain = domains.find((d) => d.id === conversion.domainId)?.name;
  // Drafts have nothing to analyse yet, so they open on the install view.
  const shown: Tab = isTab(tab) ? tab : (conversion.status === 'Draft' ? 'install' : 'analytics');
  return (
    <div className="container">
      <div className="page-header">
        <div className="page-title-section">
          <h1 className="page-title">{conversion.name}</h1>
          <p className="page-subtitle">
            <StatusBadge status={conversion.status} />{' '}
            {conversion.suspendedByPlan && <><SuspendedBadge />{' '}</>}
            {activating && 'Covered routes are being updated.'}
          </p>
        </div>
        {canManage && conversion.status !== 'Archived' && (
          <div className="page-actions">
            <Link className="btn btn-sm btn-secondary" to={`/conversions/${conversion.id}/edit`}>Edit</Link>
            <LifecycleActions conversion={conversion} onChange={setConversion} canActivate={entitled} />
          </div>
        )}
      </div>

      {!entitled && <UpgradeHint entitlement="conversions" message="Conversion tracking is not included in this workspace Owner's plan, so this conversion is paused." />}
      {suspended && <SuspendedWorkspaceHint />}

      <div className="cv-tabs" role="tablist">
        {(['analytics', 'install', 'events'] as const).map((t) => (
          <button key={t} role="tab" aria-selected={shown === t} className={`btn btn-sm ${shown === t ? 'btn-primary' : 'btn-secondary'}`} onClick={() => setTab(t)}>
            {TAB_LABELS[t]}
          </button>
        ))}
      </div>

      {analyticsPaused && shown !== 'install' && <AnalyticsPausedPanel pause={analyticsPaused} />}
      {!analyticsPaused && shown === 'analytics' && <ConversionAnalytics conversion={conversion} />}
      {shown === 'install' && (
        <InstallView conversion={conversion} domain={domain} canManage={canManage} onChange={setConversion} onTestSent={() => setTab('events')} />
      )}
      {!analyticsPaused && shown === 'events' && <EventLog conversion={conversion} />}
    </div>
  );
};

export default ConversionDetail;
