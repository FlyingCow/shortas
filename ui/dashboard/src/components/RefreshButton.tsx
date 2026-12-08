import React from 'react';
import { RefreshCw } from 'lucide-react';

interface RefreshButtonProps {
  onClick: () => void;
  /** True while the page is reloading: the icon spins and the button is disabled. */
  loading?: boolean;
  /** What is refreshed, for the tooltip and screen readers. */
  label?: string;
}

/**
 * The one refresh control of the dashboard. It sits at the end of the first
 * control row under the page title, and it is also where a reload shows:
 * pages keep their data on screen and spin this icon instead of a spinner.
 */
const RefreshButton: React.FC<RefreshButtonProps> = ({ onClick, loading = false, label = 'Refresh' }) => (
  <button
    type="button"
    className="btn btn-outline btn-sm btn-refresh"
    onClick={onClick}
    disabled={loading}
    title={label}
    aria-label={label}
    aria-busy={loading}
  >
    <RefreshCw size={14} className={loading ? 'icon-spin' : undefined} aria-hidden />
  </button>
);

export default RefreshButton;
