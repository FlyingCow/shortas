import React from 'react';
import { Link } from 'react-router-dom';
import { ChevronLeft, RefreshCw, Search } from 'lucide-react';
import { RouteDto } from '../../services/api';
import { statusBadgeClass, statusLabel } from './routeHelpers';

interface RoutesRailProps {
  routes: RouteDto[];
  currentId: string | null;
  search: string;
  onSearch: (search: string) => void;
  loading: boolean;
  hasMore: boolean;
  loadingMore: boolean;
  onLoadMore: () => void;
  routeHref: (route: RouteDto) => string;
  onBack: () => void;
  /** Dimmed and unresponsive while a form or the QR designer is shown. */
  inert: boolean;
}

/** The narrow list of routes beside a route's detail views. */
const RoutesRail: React.FC<RoutesRailProps> = ({
  routes,
  currentId,
  search,
  onSearch,
  loading,
  hasMore,
  loadingMore,
  onLoadMore,
  routeHref,
  onBack,
  inert,
}) => (
  <aside
    className={`rp-rail${inert ? ' inert' : ''}`}
    aria-label="Routes"
    aria-disabled={inert || undefined}
    data-testid="routes-rail"
  >
    <div className="rp-rail-head">
      <button type="button" className="rp-rail-back" onClick={onBack} tabIndex={inert ? -1 : undefined}>
        <ChevronLeft size={14} />
        All routes
      </button>
      <div className="search-box rp-rail-search">
        {loading && search.trim() ? <RefreshCw size={14} className="icon-spin" /> : <Search size={14} />}
        <input
          type="text"
          placeholder="Search routes..."
          aria-label="Search routes in the rail"
          value={search}
          tabIndex={inert ? -1 : undefined}
          onChange={(e) => onSearch(e.target.value)}
        />
      </div>
    </div>
    <nav className="rp-rail-list">
      {routes.map((route) => {
        const current = route.id === currentId;
        return (
          <Link
            key={route.id || route.link}
            to={routeHref(route)}
            className={`rp-rail-item${current ? ' current' : ''}`}
            aria-current={current ? 'page' : undefined}
            title={`${route.link} (${statusLabel(route.status)})`}
            tabIndex={inert ? -1 : undefined}
            onClick={(e) => {
              if (inert) e.preventDefault();
            }}
          >
            <span className={`rp-status-dot ${statusBadgeClass(route.status)}`} aria-hidden="true" />
            <span className="rp-rail-link">{route.link}</span>
          </Link>
        );
      })}
      {!loading && routes.length === 0 && <p className="rp-rail-empty">No routes found</p>}
      {hasMore && (
        <button
          type="button"
          className="btn btn-outline btn-sm rp-rail-more"
          onClick={onLoadMore}
          disabled={loadingMore}
          tabIndex={inert ? -1 : undefined}
        >
          {loadingMore ? 'Loading…' : 'Load more'}
        </button>
      )}
    </nav>
  </aside>
);

export default RoutesRail;
