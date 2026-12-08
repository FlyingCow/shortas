import { RouteDto, RouteSort } from '../../services/api';
import { getRouteImagesBaseUrl } from '../../config/runtimeEnv';

export const ROUTES_PAGE_SIZE = 50;

export type RouteStatusFilter = 'all' | 'active' | 'inactive' | 'blocked';
export type ClicksPeriod = '7d' | '30d' | '90d';

/** What the route table shows: shared by the table and the rail. */
export interface RoutesQuery {
  search: string;
  status: RouteStatusFilter;
  sort: RouteSort;
  page: number;
}

export const DEFAULT_ROUTES_QUERY: RoutesQuery = {
  search: '',
  status: 'all',
  sort: 'created_desc',
  page: 1,
};

/** The status value the routes API matches exactly, or undefined for all. */
export const statusParam = (status: RouteStatusFilter): string | undefined => {
  switch (status) {
    case 'active': return 'Active';
    case 'inactive': return 'Inactive';
    case 'blocked': return 'Blocked';
    default: return undefined;
  }
};

export const PERIOD_DAYS: Record<ClicksPeriod, number> = { '7d': 7, '30d': 30, '90d': 90 };

export const isRouteBlocked = (status: string): boolean =>
  status.toLowerCase().startsWith('blocked');

export const statusBadgeClass = (status: string): string => {
  if (isRouteBlocked(status)) return 'badge-error';
  if (status.toLowerCase() === 'active') return 'badge-success';
  return 'badge-secondary';
};

export const statusLabel = (status: string): string =>
  isRouteBlocked(status) ? 'Blocked' : status;

/** The route's public short URL, e.g. https://sho.rt/abc. */
export const shortUrl = (route: RouteDto): string => {
  const domain = route.domain?.name || 'example.com';
  return `https://${domain}/${route.link.replace(/^\//, '')}`;
};

export const faviconUrl = (route: RouteDto, refreshKey: number): string | null => {
  if (!route.properties?.ownerId || !route.id) return null;
  return `${getRouteImagesBaseUrl()}/route-images/${route.properties.ownerId}/${route.id}/fav.ico${refreshKey ? `?t=${refreshKey}` : ''}`;
};

/** The host and path of a destination, without its scheme. */
export const displayDest = (dest: string): string => dest.replace(/^https?:\/\//i, '');
