import { BreakdownRow, CurrencyFigures } from '../../services/api';

export const PERIODS = [
  { days: 7, label: '7D' },
  { days: 30, label: '30D' },
  { days: 90, label: '90D' },
] as const;

const isoDay = (d: Date) => d.toISOString().slice(0, 10);

/** The last `days` UTC days, today included, like the API's default. */
export function periodDates(days: number, now = new Date()): { from: string; to: string } {
  const from = new Date(now.getTime() - (days - 1) * 86_400_000);
  return { from: isoDay(from), to: isoDay(now) };
}

/** "Mar 4", in UTC, as the API counts days. */
export function shortDate(iso: string): string {
  return new Date(`${iso}T00:00:00Z`).toLocaleDateString('en-US', { month: 'short', day: 'numeric', timeZone: 'UTC' });
}

export function formatRate(rate: number | null): string {
  if (rate == null) return 'Unavailable';
  const pct = rate * 100;
  return `${pct < 10 && pct !== 0 ? pct.toFixed(1) : pct.toFixed(0)}%`;
}

export function formatMoney(value: string | null | undefined, currency: string): string {
  if (value == null) return '–';
  const n = Number(value);
  try {
    return new Intl.NumberFormat('en-US', { style: 'currency', currency, maximumFractionDigits: 2 }).format(n);
  } catch {
    return `${n.toFixed(2)} ${currency}`;
  }
}

/** "45s", "4m", "1h 10m", "2d 3h". */
export function formatDuration(ms: number): string {
  const s = Math.round(ms / 1000);
  if (s < 60) return `${s}s`;
  const m = Math.round(s / 60);
  if (m < 60) return `${m}m`;
  const h = Math.floor(m / 60);
  if (h < 24) return m % 60 ? `${h}h ${m % 60}m` : `${h}h`;
  const d = Math.floor(h / 24);
  return h % 24 ? `${d}d ${h % 24}h` : `${d}d`;
}

export type ChangeModifier = 'positive' | 'negative' | 'neutral';

/** Change from the previous period; none when it had no data. */
export function formatChange(current: number, previous: number | null, periodLabel: string): { text: string; mod: ChangeModifier } {
  if (previous == null || previous === 0) return { text: 'No earlier data', mod: 'neutral' };
  const pct = ((current - previous) / previous) * 100;
  if (Math.abs(pct) < 0.5) return { text: `Flat vs prior ${periodLabel}`, mod: 'neutral' };
  const up = pct > 0;
  return { text: `${up ? '+' : ''}${pct.toFixed(0)}% vs prior ${periodLabel}`, mod: up ? 'positive' : 'negative' };
}

export function currencyFigures(list: CurrencyFigures[], currency: string): CurrencyFigures | undefined {
  return list.find((c) => c.currency === currency);
}

export type SortKey = 'key' | 'clicks' | 'conversions' | 'rate' | 'revenue';

/** Sorted copy; revenue in the given currency. */
export function sortRows(rows: BreakdownRow[], key: SortKey, currency: string, descending = true): BreakdownRow[] {
  const value = (r: BreakdownRow): number | string => {
    switch (key) {
      case 'key': return r.key;
      case 'clicks': return r.clicks ?? -1;
      case 'conversions': return r.conversions;
      case 'rate': return r.rate ?? -1;
      case 'revenue': return Number(r.revenue[currency] ?? 0);
    }
  };
  return [...rows].sort((a, b) => {
    const [x, y] = [value(a), value(b)];
    const c = typeof x === 'string' ? x.localeCompare(y as string) : (x as number) - (y as number);
    // Ties stay in name order either way.
    return (descending ? -c : c) || a.key.localeCompare(b.key);
  });
}

/** What the click pipeline stores when it could not tell a country, device or browser. */
export const UNKNOWN = '_unknown';

export const displayKey = (key: string) => (key === UNKNOWN || key === '' ? 'Unknown' : key);
