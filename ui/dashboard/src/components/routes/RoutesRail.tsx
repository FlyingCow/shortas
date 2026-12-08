import React from 'react';
import { Link } from 'react-router-dom';
import { ChevronLeft, RefreshCw, Search } from 'lucide-react';
import { RouteDto } from '../../services/api';
import RouteIcon from './RouteIcon';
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
  iconRefreshKey: number;
}

/** The narrow list of routes beside a route's detail views: the list's cards
 * without the destination or clicks. */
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
  iconRefreshKey,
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
            className={`card rp-rail-item${current ? ' current' : ''}`}
            aria-current={current ? 'page' : undefined}
            title={route.domain?.name ? `${route.domain.name}/${route.link}` : route.link}
            tabIndex={inert ? -1 : undefined}
            onClick={(e) => {
              if (inert) e.preventDefault();
            }}
          >
            <RouteIcon route={route} iconRefreshKey={iconRefreshKey} small />
            <span className="rp-rail-item-details">
              <span className="rp-rail-item-name">
                <span className="rp-rail-link">{route.link}</span>
                <span className={`badge ${statusBadgeClass(route.status)}`}>{statusLabel(route.status)}</span>
              </span>
              {route.domain?.name && (
                <span className="rp-rail-item-short">{route.domain.name}/{route.link}</span>
              )}
            </span>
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
