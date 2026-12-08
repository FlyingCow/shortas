import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { ChevronLeft, Copy, Edit, Plus, QrCode, ShieldOff, Trash2 } from 'lucide-react';
import { useLocation, useNavigate } from 'react-router-dom';
import { apiService, DomainDto, RouteDto } from '../../services/api';
import { useAlert } from '../../contexts/AlertContext';
import { useWorkspace } from '../../contexts/WorkspaceContext';
import { useEntitlement, useWorkspaceSuspended } from '../../hooks/useEntitlement';
import { useAnalyticsPaused } from '../../hooks/useAnalyticsPaused';
import LoadingSpinner from '../LoadingSpinner';
import RouteForm from '../RouteForm';
import QRCodeDesigner from '../QRCodeDesigner';
import { LockMark, SuspendedWorkspaceHint, UpgradeHint } from '../plans/PlanHints';
import '../DesignSystem.css';
import './RoutesPage.css';
import RouteDetail from './RouteDetail';
import RoutesList, { RoutesLayout } from './RoutesList';
import RoutesRail from './RoutesRail';
import { RouteActionGroup } from './RouteActionsMenu';
import { useRoutesPage } from './useRoutesPage';
import {
  ClicksPeriod,
  DEFAULT_ROUTES_QUERY,
  ROUTES_PAGE_SIZE,
  RoutesQuery,
  isRouteBlocked,
  shortUrl,
} from './routeHelpers';

export type RoutesView = 'list' | 'new' | 'detail' | 'edit' | 'qr';

// Maps a /routes/* pathname to the view it addresses. Returns null for
// paths that don't correspond to any view (the page redirects to /routes).
export const parseRoutesPath = (
  pathname: string
): { view: RoutesView; routeId: string | null } | null => {
  const rest = pathname.replace(/^\/routes\/?/, '').replace(/\/+$/, '');
  if (!rest) return { view: 'list', routeId: null };
  const parts = rest.split('/');
  if (parts.length === 1) {
    if (parts[0] === 'new') return { view: 'new', routeId: null };
    return { view: 'detail', routeId: decodeURIComponent(parts[0]) };
  }
  if (parts.length === 2 && (parts[1] === 'edit' || parts[1] === 'qr')) {
    return { view: parts[1], routeId: decodeURIComponent(parts[0]) };
  }
  return null;
};

export const routePath = (id: string, sub?: 'edit' | 'qr') =>
  `/routes/${encodeURIComponent(id)}${sub ? `/${sub}` : ''}`;

export const LAYOUT_STORAGE_KEY = 'shortas.routesLayout';

/** The route list layout chosen last time; the list unless the grid was chosen. */
const readLayout = (): RoutesLayout => {
  try {
    return localStorage.getItem(LAYOUT_STORAGE_KEY) === 'grid' ? 'grid' : 'list';
  } catch {
    return 'list';
  }
};

const routeHref = (route: RouteDto) => (route.id ? routePath(route.id) : '/routes');

const RoutesPage: React.FC = () => {
  const { workspaces, currentWorkspaceId, refreshEntitlements } = useWorkspace();
  // The Owner's plan suspended this workspace: routes stay served, but read-only.
  const readOnly = useWorkspaceSuspended();
  // The Owner's plan allows no more routes across their workspaces.
  const routeLimit = useEntitlement('routes');
  const isOwner = workspaces.find((w) => w.id === currentWorkspaceId)?.userRole === 'Owner';
  // The Owner is over their monthly click limit: no charts or counts until it resets.
  const analyticsPaused = useAnalyticsPaused();
  const { showToast, showConfirm } = useAlert();
  const navigate = useNavigate();
  const location = useLocation();

  // The URL is the single source of truth for which view is shown.
  const parsedPath = parseRoutesPath(location.pathname);
  const view: RoutesView = parsedPath?.view ?? 'list';
  const routeId = parsedPath?.routeId ?? null;
  const isEditing = view === 'new' || view === 'edit';
  const hasDetail = view !== 'list';

  // What the table lists; the rail lists the same. Kept while moving between
  // views, reset when the workspace changes.
  const [query, setQuery] = useState<RoutesQuery>(DEFAULT_ROUTES_QUERY);
  const [period, setPeriod] = useState<ClicksPeriod>('7d');
  const [layout, setLayout] = useState<RoutesLayout>(readLayout);
  const changeLayout = (next: RoutesLayout) => {
    setLayout(next);
    try {
      localStorage.setItem(LAYOUT_STORAGE_KEY, next);
    } catch {
      // Storage unavailable: the choice lasts for this visit only.
    }
  };
  const data = useRoutesPage(query, currentWorkspaceId, period, !analyticsPaused);

  const changeQuery = useCallback((change: Partial<RoutesQuery>) => {
    // Any change other than the page starts again from the first page.
    setQuery((q) => ({ ...q, ...change, page: change.page ?? 1 }));
  }, []);

  // The rail starts with the table's page and can load the pages after it.
  const [railExtra, setRailExtra] = useState<RouteDto[]>([]);
  const [railLoadingMore, setRailLoadingMore] = useState(false);
  useEffect(() => {
    setRailExtra([]);
  }, [data.routes]);
  const railRoutes = useMemo(() => [...data.routes, ...railExtra], [data.routes, railExtra]);
  const railShownThrough = (query.page - 1) * ROUTES_PAGE_SIZE + railRoutes.length;
  const railHasMore = railShownThrough < data.totalCount;
  const loadMoreIntoRail = async () => {
    setRailLoadingMore(true);
    try {
      const nextPage = query.page + Math.ceil(railRoutes.length / ROUTES_PAGE_SIZE);
      const more = await data.loadPage(nextPage);
      setRailExtra((extra) => [...extra, ...more]);
    } catch (err) {
      console.error('Failed to load more routes:', err);
      showToast('Failed to load more routes.', 'error');
    } finally {
      setRailLoadingMore(false);
    }
  };

  // Full route fetched by id when the URL points at a route that isn't
  // loaded (deep link, or on another page of the results).
  const [fetchedRoute, setFetchedRoute] = useState<RouteDto | null>(null);
  const activeRoute: RouteDto | null = routeId
    ? railRoutes.find((r) => r.id === routeId) ?? (fetchedRoute?.id === routeId ? fetchedRoute : null)
    : null;
  const selectedRoute = view === 'detail' ? activeRoute : null;
  const editingRoute = view === 'edit' ? activeRoute : null;
  const qrDesignerRoute = view === 'qr' ? activeRoute : null;

  const [domains, setDomains] = useState<DomainDto[]>([]);
  useEffect(() => {
    (async () => {
      try {
        const [userDomainsResponse, sharedDomains] = await Promise.all([
          apiService.domains.list({ page: 1, pageSize: 100 }),
          apiService.domains.listShared().catch(() => [] as DomainDto[]),
        ]);
        // Shared domains first, then the user's own.
        setDomains([...sharedDomains, ...userDomainsResponse.data]);
      } catch (err) {
        console.error('Failed to fetch domains:', err);
      }
    })();
  }, []);

  // A saved route's favicon is fetched in the background: reload shortly after.
  const [iconRefreshKey, setIconRefreshKey] = useState(0);
  const iconRefreshTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const reloadRef = useRef(data.reload);
  reloadRef.current = data.reload;
  const scheduleIconRefresh = useCallback(() => {
    if (iconRefreshTimeoutRef.current) clearTimeout(iconRefreshTimeoutRef.current);
    iconRefreshTimeoutRef.current = setTimeout(() => {
      reloadRef.current().then(() => setIconRefreshKey((k) => k + 1));
      iconRefreshTimeoutRef.current = null;
    }, 2000);
  }, []);
  useEffect(() => () => {
    if (iconRefreshTimeoutRef.current) clearTimeout(iconRefreshTimeoutRef.current);
  }, []);

  // currentWorkspaceId starts as null and resolves asynchronously, so only a
  // change from one real workspace to another counts as a user switch — the
  // initial resolution must not wipe out a deep link.
  const prevWorkspaceIdRef = useRef(currentWorkspaceId);
  useEffect(() => {
    const prev = prevWorkspaceIdRef.current;
    prevWorkspaceIdRef.current = currentWorkspaceId;
    if (prev !== null && prev !== currentWorkspaceId) {
      // The route on screen may not be in the new workspace: return to the
      // list rather than leave a route that's gone on screen.
      setQuery(DEFAULT_ROUTES_QUERY);
      setFetchedRoute(null);
      navigate('/routes');
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [currentWorkspaceId]);

  // Unknown /routes/* sub-paths fall back to the list.
  useEffect(() => {
    if (!parsedPath) navigate('/routes', { replace: true });
  }, [parsedPath, navigate]);

  // Resolve a route id that isn't loaded by fetching it.
  useEffect(() => {
    if (!routeId || data.loading) return;
    if (railRoutes.some((r) => r.id === routeId)) return;
    if (fetchedRoute?.id === routeId) return;
    let cancelled = false;
    apiService.routes
      .get(routeId)
      .then((route: RouteDto) => {
        if (cancelled) return;
        if (route?.id) setFetchedRoute(route);
        else navigate('/routes', { replace: true });
      })
      .catch(() => {
        if (!cancelled) navigate('/routes', { replace: true });
      });
    return () => {
      cancelled = true;
    };
  }, [routeId, railRoutes, data.loading, fetchedRoute, navigate]);

  // Parent of the current view: edit/qr return to the route's analytics,
  // new/detail return to the list.
  const parentPath =
    (view === 'edit' || view === 'qr') && routeId ? routePath(routeId) : '/routes';

  useEffect(() => {
    if (view !== 'qr' && !isEditing) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        // An open navigation drawer takes priority over leaving the view.
        if (document.body.classList.contains('nav-drawer-open')) return;
        navigate(parentPath);
        e.preventDefault();
        e.stopImmediatePropagation();
      }
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [view, isEditing, parentPath, navigate]);

  useEffect(() => {
    if (isEditing || view === 'qr') return;
    const isInputFocused = () => {
      const el = document.activeElement as HTMLElement | null;
      if (!el || el === document.body) return false;
      const tag = el.tagName;
      return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || el.isContentEditable;
    };
    const onKey = (e: KeyboardEvent) => {
      if (isInputFocused()) return;
      if (((e.ctrlKey || e.metaKey) || e.altKey) && e.key.toLowerCase() === 'n') {
        navigate('/routes/new');
        e.preventDefault();
      }
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [isEditing, view, navigate]);

  const handleEditRoute = (route: RouteDto) => {
    if (route.id) navigate(routePath(route.id, 'edit'));
  };

  const handleOpenQr = (route: RouteDto) => {
    if (route.id) navigate(routePath(route.id, 'qr'));
  };

  const handleCopyRouteUrl = async (route: RouteDto) => {
    try {
      await navigator.clipboard.writeText(shortUrl(route));
      showToast('Link copied', 'success');
    } catch (err) {
      console.error('Failed to copy URL:', err);
      showToast('Failed to copy the link', 'error');
    }
  };

  const handleDeleteRoute = async (route: RouteDto) => {
    const confirmed = await showConfirm(
      `Are you sure you want to delete the route "${route.link}"?`,
      'Delete route',
      { confirmLabel: 'Delete', variant: 'danger' }
    );
    if (!confirmed) return;
    if (!route.id) {
      showToast('Cannot delete route: missing ID', 'error');
      return;
    }
    try {
      await apiService.routes.delete(route.id);
      await data.reload();
      if (routeId === route.id) {
        setFetchedRoute(null);
        navigate('/routes');
      }
    } catch (err) {
      console.error('Failed to delete route:', err);
      showToast('Failed to delete route. Please try again.', 'error');
    }
  };

  const handleUnblockRoute = async (route: RouteDto) => {
    if (!route.id) {
      showToast('Cannot unblock route: missing ID', 'error');
      return;
    }
    const confirmed = await showConfirm(
      `Are you sure you want to unblock the route "${route.link}"? This will make it active again.`,
      'Unblock route',
      { confirmLabel: 'Unblock', variant: 'primary' }
    );
    if (!confirmed) return;
    try {
      await apiService.routes.unblock(route.id);
      await data.reload();
      showToast('Route unblocked successfully', 'success');
    } catch (err) {
      console.error('Failed to unblock route:', err);
      showToast('Failed to unblock route. Please try again.', 'error');
    }
  };

  // Routes the plan keeps active, among those loaded: what a suspended one can swap with.
  const activeRoutes = railRoutes.filter((r) => r.id && !r.suspendedByPlan);

  const handleSwapRoute = async (route: RouteDto, withId: string) => {
    if (!route.id) return;
    try {
      await apiService.plans.swapRoute(route.id, withId);
      showToast(`${route.link} will redirect again shortly. The route you chose is now suspended.`, 'success');
      await Promise.all([data.reload(), refreshEntitlements?.()]);
    } catch (err: any) {
      showToast(err.response?.data?.message || 'Failed to swap routes', 'error');
    }
  };

  const actionsFor = (route: RouteDto): RouteActionGroup[] => {
    const groups: RouteActionGroup[] = [
      {
        actions: [
          { key: 'copy', label: 'Copy URL', icon: <Copy size={14} />, onSelect: () => handleCopyRouteUrl(route) },
          { key: 'qr', label: 'QR Code', icon: <QrCode size={14} />, onSelect: () => handleOpenQr(route) },
          ...(!readOnly
            ? [{ key: 'edit', label: 'Edit', icon: <Edit size={14} />, onSelect: () => handleEditRoute(route) }]
            : []),
          ...(!readOnly && isRouteBlocked(route.status)
            ? [{ key: 'unblock', label: 'Unblock', icon: <ShieldOff size={14} />, onSelect: () => handleUnblockRoute(route) }]
            : []),
        ],
      },
    ];
    if (isOwner && !readOnly && route.suspendedByPlan) {
      groups.push({
        heading: `Make ${route.link} active in place of`,
        actions: activeRoutes.map((r) => ({
          key: `swap-${r.id}`,
          label: r.link,
          onSelect: () => handleSwapRoute(route, r.id as string),
        })),
      });
    }
    if (!readOnly) {
      groups.push({
        actions: [
          { key: 'delete', label: 'Delete', icon: <Trash2 size={14} />, danger: true, onSelect: () => handleDeleteRoute(route) },
        ],
      });
    }
    return groups;
  };

  const createControl = readOnly ? null : (
    <button
      className="btn btn-primary btn-sm rp-create-btn"
      onClick={() => navigate('/routes/new')}
      disabled={routeLimit.locked}
      title={routeLimit.locked ? "The Owner's plan allows no more routes" : undefined}
    >
      <Plus size={16} />
      New route
      {routeLimit.locked && <LockMark entitlement="routes" />}
    </button>
  );

  const notice = readOnly ? (
    <SuspendedWorkspaceHint />
  ) : routeLimit.locked ? (
    <UpgradeHint
      entitlement="routes"
      message={`The Owner's plan allows ${routeLimit.value ?? 0} route${routeLimit.value === 1 ? '' : 's'}, and ${routeLimit.used ?? 0} are in use.`}
    />
  ) : null;

  if (!hasDetail) {
    return (
      <div className="routes-page container">
        <RoutesList
          routes={data.routes}
          totalCount={data.totalCount}
          loading={data.loading}
          error={data.error}
          onRetry={data.reload}
          query={query}
          onQueryChange={changeQuery}
          period={period}
          onPeriodChange={setPeriod}
          clicks={data.clicks}
          iconRefreshKey={iconRefreshKey}
          routeHref={routeHref}
          onOpen={(route) => route.id && navigate(routePath(route.id))}
          actionsFor={actionsFor}
          createControl={createControl}
          notice={notice && <div className="rp-notice">{notice}</div>}
          layout={layout}
          onLayoutChange={changeLayout}
        />
      </div>
    );
  }

  const inert = isEditing || view === 'qr';

  return (
    <div className={`routes-page has-detail${inert ? ' editing' : ''}`}>
      <RoutesRail
        routes={railRoutes}
        currentId={routeId}
        search={query.search}
        onSearch={(search) => changeQuery({ search })}
        loading={data.loading}
        hasMore={railHasMore}
        loadingMore={railLoadingMore}
        onLoadMore={loadMoreIntoRail}
        routeHref={routeHref}
        onBack={() => navigate('/routes')}
        inert={inert}
        iconRefreshKey={iconRefreshKey}
      />

      <div className="rp-detail">
        <div className="rs-mobile-back">
          <button
            type="button"
            className="btn btn-outline btn-sm"
            onClick={() => navigate('/routes')}
          >
            <ChevronLeft size={16} />
            Routes
          </button>
        </div>
        {readOnly && <div className="rp-detail-notice"><SuspendedWorkspaceHint /></div>}
        {routeId && !activeRoute ? (
          <div className="welcome-content">
            <LoadingSpinner />
          </div>
        ) : qrDesignerRoute ? (() => {
          const domain = qrDesignerRoute.domain?.name ?? '';
          const link = (qrDesignerRoute.link ?? '').replace(/^\//, '');
          const qrUrl = domain ? `http://${domain}/${link}` : '';
          return (
            <div className="route-qr-content" style={{ padding: '1.5rem' }}>
              <div className="route-qr-header" style={{ marginBottom: '1rem' }}>
                <h2 style={{ margin: '0 0 0.25rem 0', fontSize: '1.25rem' }}>QR Code</h2>
                {qrUrl && <p style={{ margin: 0, fontSize: '0.875rem', color: 'var(--text-muted)' }}>{qrUrl}</p>}
              </div>
              {qrUrl ? (
                <QRCodeDesigner
                  url={qrUrl}
                  routeId={qrDesignerRoute.id}
                  ownerId={qrDesignerRoute.properties?.ownerId}
                />
              ) : (
                <div className="db-empty" style={{ padding: '3rem 2rem' }}>
                  <p>This route has no domain. Assign a domain to generate a QR code URL.</p>
                </div>
              )}
              <div style={{ marginTop: '1.5rem', display: 'flex', justifyContent: 'flex-end' }}>
                <button
                  type="button"
                  className="btn btn-outline"
                  onClick={() => navigate(parentPath)}
                >
                  Cancel
                </button>
              </div>
            </div>
          );
        })() : isEditing ? (
          <div className="route-qr-content" style={{ padding: '1.5rem' }}>
            <div className="route-qr-header" style={{ marginBottom: '1rem' }}>
              <h2 style={{ margin: '0 0 0.25rem 0', fontSize: '1.25rem' }}>
                {editingRoute ? 'Edit Route' : 'Create New Route'}
              </h2>
              <p style={{ margin: 0, fontSize: '0.875rem', color: 'var(--text-muted)' }}>
                {editingRoute ? 'Update destination and options' : 'Set up a new shortened link'}
              </p>
            </div>
            <RouteForm
              route={editingRoute}
              domains={domains}
              workspaces={workspaces}
              showWorkspace
              onSave={async (formData) => {
                let savedId: string | undefined;
                if (editingRoute?.id) {
                  await apiService.routes.update(editingRoute.id, formData);
                  savedId = editingRoute.id;
                } else {
                  const created = await apiService.routes.create(formData);
                  savedId = created?.id;
                }
                setFetchedRoute(null);
                await data.reload();
                navigate(savedId ? routePath(savedId) : '/routes');
                scheduleIconRefresh();
              }}
              onCancel={() => navigate(parentPath)}
            />
          </div>
        ) : selectedRoute ? (
          <RouteDetail
            route={selectedRoute}
            readOnly={readOnly}
            workspaceId={currentWorkspaceId}
            workspaces={workspaces}
            analyticsPaused={analyticsPaused}
            onEdit={handleEditRoute}
            onQr={handleOpenQr}
          />
        ) : null}
      </div>
    </div>
  );
};

export default RoutesPage;
