import React from 'react';
import { Link2 } from 'lucide-react';
import { RouteDto } from '../../services/api';
import { faviconUrl } from './routeHelpers';

interface RouteIconProps {
  route: RouteDto;
  iconRefreshKey: number;
  /** A smaller tile, for the rail. */
  small?: boolean;
}

/** The route's favicon in a tile, or a link icon when it has none. */
const RouteIcon: React.FC<RouteIconProps> = ({ route, iconRefreshKey, small }) => {
  const url = faviconUrl(route, iconRefreshKey);
  const [failed, setFailed] = React.useState(false);
  React.useEffect(() => setFailed(false), [url]);
  return (
    <div className={`rp-route-card-icon${small ? ' small' : ''}`}>
      {url && !failed ? (
        <img key={`favicon-${route.id}-${iconRefreshKey}`} src={url} alt="" onError={() => setFailed(true)} />
      ) : (
        <Link2 size={small ? 14 : 18} />
      )}
    </div>
  );
};

export default RouteIcon;
