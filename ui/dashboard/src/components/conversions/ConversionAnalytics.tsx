import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  Area,
  AreaChart,
  Bar,
  BarChart,
  CartesianGrid,
  LabelList,
  Line,
  LineChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from 'recharts';
import { ArrowDown, ArrowUp, SlidersHorizontal } from 'lucide-react';
import {
  apiService,
  BreakdownRow,
  ConversionDto,
  ConversionFunnel,
  ConversionStatsParams,
  ConversionSummary,
  ConversionTimeseries,
  RouteDto,
  TimeToConvertBucket,
} from '../../services/api';
import { getCountryDisplayName as countryName } from '../../utils/countries';
import Dropdown from '../Dropdown';
import LoadingSpinner from '../LoadingSpinner';
import RefreshButton from '../RefreshButton';
import WorldMap from '../WorldMap';
import {
  currencyFigures,
  formatChange,
  formatDuration,
  formatMoney,
  formatRate,
  periodDates,
  PERIODS,
  shortDate,
  SortKey,
  sortRows,
  UNKNOWN,
  displayKey,
} from './analyticsFormat';
import { errorMessage } from './validation';

const countryLabel = (key: string) => (key === UNKNOWN ? displayKey(key) : countryName(key));

interface Data {
  summary: ConversionSummary;
  timeseries: ConversionTimeseries;
  funnel: ConversionFunnel;
  timeToConvert: TimeToConvertBucket[];
  routes: BreakdownRow[];
  countries: BreakdownRow[];
  devices: BreakdownRow[];
  browsers: BreakdownRow[];
  sources: BreakdownRow[];
}

type Segment = Pick<ConversionStatsParams, 'routeId' | 'country' | 'device' | 'browser'>;
type Options = Record<keyof Segment, string[]>;

const SERIES = 'var(--primary-500)';
const AXIS = { stroke: 'var(--text-muted)', fontSize: 11, tickLine: false, axisLine: false } as const;

const Empty: React.FC<{ children?: React.ReactNode }> = ({ children }) => (
  <div className="cva-empty">{children ?? 'No conversions in this period.'}</div>
);

const Card: React.FC<{ title: string; desc?: React.ReactNode; children: React.ReactNode; className?: string }> = ({
  title,
  desc,
  children,
  className,
}) => (
  <section className={`chart-card cva-card ${className ?? ''}`} aria-label={title}>
    <div className="chart-header">
      <h3 className="chart-title">{title}</h3>
      {desc && <p className="chart-desc">{desc}</p>}
    </div>
    {children}
  </section>
);

const ChartTooltip = ({ active, payload, label, format }: any) => {
  if (!active || !payload?.length) return null;
  const rows = payload.filter((p: any) => p.value != null);
  if (!rows.length) return null;
  return (
    <div className="db-tooltip">
      <div className="db-tooltip-label">{label}</div>
      <div className="db-tooltip-row">
        <span className="db-tooltip-name">{rows[0].name}</span>
        <span className="db-tooltip-value">{format(rows[0].value)}</span>
      </div>
      {rows[0].payload?.incomplete && <div className="db-tooltip-label">Clicks can still convert</div>}
    </div>
  );
};

// ---------------------------------------------------------------------------

const Tile: React.FC<{ label: string; value: string; change?: { text: string; mod: string }; note?: string }> = ({
  label,
  value,
  change,
  note,
}) => (
  <div className="stats-card cva-tile">
    <div className="stats-content">
      <div className="stats-value">{value}</div>
      <div className="stats-label">{label}</div>
      {change && (
        <div className={`stats-change ${change.mod}`}>
          {change.mod === 'positive' && <ArrowUp size={12} aria-hidden />}
          {change.mod === 'negative' && <ArrowDown size={12} aria-hidden />}
          {change.text}
        </div>
      )}
      {note && <div className="cva-tile-note">{note}</div>}
    </div>
  </div>
);

const KeyFigures: React.FC<{ summary: ConversionSummary; currency: string; days: number }> = ({ summary, currency, days }) => {
  const { current, previous } = summary;
  const cur = currencyFigures(current.currencies, currency);
  const prev = currencyFigures(previous.currencies, currency);
  const hadPrevious = previous.conversions > 0 || previous.clicks > 0;
  const change = (c: number | null | undefined, p: number | null | undefined) =>
    c == null ? undefined : formatChange(c, hadPrevious ? p ?? 0 : null, `${days}d`);
  const num = (v: string | null | undefined) => (v == null ? null : Number(v));
  return (
    <div className="stats-grid cva-tiles">
      <Tile label="Conversions" value={current.conversions.toLocaleString()} change={change(current.conversions, previous.conversions)} />
      <Tile
        label="Conversion rate"
        value={formatRate(current.rate)}
        change={change(current.rate, previous.rate)}
        note={current.rate == null ? 'No trackable clicks in this period' : `${current.convertingClicks.toLocaleString()} of ${current.clicks.toLocaleString()} clicks`}
      />
      <Tile label={`Net revenue (${currency})`} value={formatMoney(cur?.netRevenue ?? '0', currency)} change={change(num(cur?.netRevenue ?? '0'), num(prev?.netRevenue ?? '0'))} />
      <Tile label="Average value" value={formatMoney(cur?.averageValue, currency)} change={change(num(cur?.averageValue), num(prev?.averageValue))} />
      <Tile label="Revenue per click" value={formatMoney(cur?.revenuePerClick, currency)} change={change(num(cur?.revenuePerClick), num(prev?.revenuePerClick))} />
    </div>
  );
};

// ---------------------------------------------------------------------------

const Trends: React.FC<{ series: ConversionTimeseries; currency: string }> = ({ series, currency }) => {
  const data = useMemo(() => {
    const days = series.days;
    return days.map((d, i) => {
      const pct = d.rate == null ? null : d.rate * 100;
      // The dotted line starts at the last complete day, so the two meet.
      const nextIncomplete = days[i + 1]?.incomplete;
      return {
        label: shortDate(d.date),
        incomplete: d.incomplete,
        conversions: d.conversions,
        revenue: Number(d.revenue[currency] ?? 0),
        rate: d.incomplete ? null : pct,
        rateIncomplete: d.incomplete || nextIncomplete ? pct : null,
      };
    });
  }, [series, currency]);
  const anyIncomplete = series.days.some((d) => d.incomplete);
  // A day whose neighbours have no value draws no line segment: mark it.
  const isolatedDot = (key: keyof typeof data[number]) => (props: { index?: number; cx?: number; cy?: number }) => {
    const i = props.index ?? 0;
    const has = (j: number) => data[j] != null && data[j][key] != null;
    if (!has(i) || has(i - 1) || has(i + 1) || props.cx == null || props.cy == null) return <g key={`${String(key)}-${i}`} />;
    return <circle key={`${String(key)}-${i}`} cx={props.cx} cy={props.cy} r={4} fill={SERIES} stroke="var(--bg-primary)" strokeWidth={2} />;
  };
  const xAxis = <XAxis dataKey="label" {...AXIS} interval="preserveStartEnd" minTickGap={16} />;
  const grid = <CartesianGrid strokeDasharray="3 3" stroke="var(--border-secondary)" vertical={false} />;

  return (
    <div className="cva-trends">
      <Card title="Conversions" desc="Final-step events, by the day they happened">
        <div className="cva-chart">
          <ResponsiveContainer width="100%" height="100%">
            <LineChart data={data} syncId="cva-trends">
              {grid}
              {xAxis}
              <YAxis {...AXIS} width={40} allowDecimals={false} />
              <Tooltip content={<ChartTooltip format={(v: number) => v.toLocaleString()} />} />
              <Line type="monotone" dataKey="conversions" name="Conversions" stroke={SERIES} strokeWidth={2} dot={false} isAnimationActive={false} />
            </LineChart>
          </ResponsiveContainer>
        </div>
      </Card>
      <Card
        title="Conversion rate"
        desc={
          anyIncomplete
            ? `By the day of the click. Dotted from ${shortDate(series.incompleteFrom)}: those clicks can still convert.`
            : 'By the day of the click'
        }
      >
        <div className="cva-chart">
          <ResponsiveContainer width="100%" height="100%">
            <LineChart data={data} syncId="cva-trends">
              {grid}
              {xAxis}
              <YAxis {...AXIS} width={40} tickFormatter={(v) => `${v}%`} />
              <Tooltip content={<ChartTooltip format={(v: number) => `${v.toFixed(1)}%`} />} />
              <Line type="monotone" dataKey="rate" name="Rate" stroke={SERIES} strokeWidth={2} dot={isolatedDot('rate')} isAnimationActive={false} />
              <Line type="monotone" dataKey="rateIncomplete" name="Rate (incomplete)" stroke={SERIES} strokeWidth={2} strokeDasharray="4 4" dot={isolatedDot('rateIncomplete')} isAnimationActive={false} legendType="none" />
            </LineChart>
          </ResponsiveContainer>
        </div>
      </Card>
      <Card title={`Net revenue (${currency})`} desc="By the day of the conversion; refunds count on that day">
        <div className="cva-chart">
          <ResponsiveContainer width="100%" height="100%">
            <AreaChart data={data} syncId="cva-trends">
              {grid}
              {xAxis}
              <YAxis {...AXIS} width={56} />
              <Tooltip content={<ChartTooltip format={(v: number) => formatMoney(String(v), currency)} />} />
              <Area type="monotone" dataKey="revenue" name="Net revenue" stroke={SERIES} fill={SERIES} fillOpacity={0.12} strokeWidth={2} dot={false} isAnimationActive={false} />
            </AreaChart>
          </ResponsiveContainer>
        </div>
      </Card>
    </div>
  );
};

// ---------------------------------------------------------------------------

export const Funnel: React.FC<{ funnel: ConversionFunnel; stepNames: Record<string, string> }> = ({ funnel, stepNames }) => {
  const top = funnel.stages[0]?.clicks ?? 0;
  if (top === 0) return <Empty>No trackable clicks in this period.</Empty>;
  return (
    <ol className="cva-funnel">
      {funnel.stages.map((s, i) => {
        const name = i === 0 ? 'Trackable clicks' : stepNames[s.step] ?? s.step;
        const inferred = s.clicks - s.observed;
        const detail =
          i === 0
            ? `${s.clicks.toLocaleString()} clicks`
            : `${s.clicks.toLocaleString()} clicks: ${s.observed.toLocaleString()} observed, ${inferred.toLocaleString()} inferred`;
        return (
          <li key={s.step || 'clicks'} className="cva-funnel-row" title={detail} tabIndex={0} aria-label={`${name}: ${detail}`}>
            <span className="cva-funnel-name">{name}</span>
            <span className="cva-funnel-track">
              <span className="cva-funnel-bar" style={{ width: `${(s.clicks / top) * 100}%` }} />
            </span>
            <span className="cva-funnel-value">
              {s.clicks.toLocaleString()}
              {s.completion != null && <span className="cva-muted"> · {formatRate(s.completion)}</span>}
            </span>
            <span className="cva-funnel-meta">
              {i > 0 && (s.medianMs != null ? `median ${formatDuration(s.medianMs)}` : 'median –')}
              {inferred > 0 && <span className="cva-muted"> · {inferred.toLocaleString()} inferred</span>}
            </span>
            <span className="cva-funnel-tip" role="tooltip">
              {i === 0 ? detail : (
                <>
                  Observed {s.observed.toLocaleString()} · Inferred {inferred.toLocaleString()}
                  {s.timedClicks > 0 && <> · timed over {s.timedClicks.toLocaleString()}</>}
                </>
              )}
            </span>
          </li>
        );
      })}
    </ol>
  );
};

// ---------------------------------------------------------------------------

/** Horizontal bars, largest first, each with its value as text. */
export const RankedBars: React.FC<{ rows: BreakdownRow[]; label?: (key: string) => string; limit?: number }> = ({
  rows,
  label = displayKey,
  limit = 8,
}) => {
  const shown = rows.filter((r) => r.conversions > 0).slice(0, limit);
  if (!shown.length) return <Empty />;
  const max = Math.max(...shown.map((r) => r.conversions));
  return (
    <ol className="cva-ranked">
      {shown.map((r) => (
        <li key={r.key} className="cva-ranked-row">
          <span className="cva-ranked-name">{label(r.key) || 'Unknown'}</span>
          <span className="cva-funnel-track">
            <span className="cva-funnel-bar" style={{ width: `${(r.conversions / max) * 100}%` }} />
          </span>
          <span className="cva-funnel-value">
            {r.conversions.toLocaleString()}
            {r.rate != null && <span className="cva-muted"> · {formatRate(r.rate)}</span>}
          </span>
        </li>
      ))}
    </ol>
  );
};

const SOURCE_COLORS: Record<string, string> = { browser: 'var(--primary-500)', server: 'var(--cva-series-2)' };

export const Sources: React.FC<{ rows: BreakdownRow[] }> = ({ rows }) => {
  const total = rows.reduce((n, r) => n + r.conversions, 0);
  if (!total) return <Empty />;
  const order = ['browser', 'server'];
  const shown = order.map((key) => rows.find((r) => r.key === key) ?? { key, conversions: 0 });
  return (
    <div>
      <div className="cva-stack" role="img" aria-label={shown.map((r) => `${r.key} ${r.conversions}`).join(', ')}>
        {shown
          .filter((r) => r.conversions > 0)
          .map((r) => (
            <span key={r.key} style={{ flexGrow: r.conversions, background: SOURCE_COLORS[r.key] }} />
          ))}
      </div>
      <ul className="cva-legend">
        {shown.map((r) => (
          <li key={r.key}>
            <span className="cva-legend-dot" style={{ background: SOURCE_COLORS[r.key] }} />
            {r.key === 'browser' ? 'Browser' : 'Server'} {r.conversions.toLocaleString()}{' '}
            <span className="cva-muted">({formatRate(r.conversions / total)})</span>
          </li>
        ))}
      </ul>
    </div>
  );
};

const COLUMNS: { key: SortKey; label: string }[] = [
  { key: 'key', label: 'Route' },
  { key: 'clicks', label: 'Clicks' },
  { key: 'conversions', label: 'Conversions' },
  { key: 'rate', label: 'Rate' },
  { key: 'revenue', label: 'Revenue' },
];

export const RoutesTable: React.FC<{ rows: BreakdownRow[]; currency: string; routeName: (id: string) => string }> = ({
  rows,
  currency,
  routeName,
}) => {
  const [sort, setSort] = useState<{ key: SortKey; desc: boolean }>({ key: 'conversions', desc: true });
  const sorted = useMemo(() => {
    const named = rows.map((r) => ({ ...r, key: routeName(r.key) }));
    return sortRows(named, sort.key, currency, sort.desc);
  }, [rows, sort, currency, routeName]);
  if (!rows.some((r) => r.conversions > 0 || (r.clicks ?? 0) > 0)) return <Empty />;
  const max = Math.max(1, ...rows.map((r) => r.conversions));
  return (
    <div className="cva-table-wrap">
      <table className="cva-table">
        <thead>
          <tr>
            {COLUMNS.map((c) => (
              <th
                key={c.key}
                aria-sort={sort.key === c.key ? (sort.desc ? 'descending' : 'ascending') : 'none'}
                className={c.key === 'key' ? '' : 'num'}
              >
                <button
                  type="button"
                  onClick={() => setSort((s) => ({ key: c.key, desc: s.key === c.key ? !s.desc : c.key !== 'key' }))}
                >
                  {c.key === 'revenue' ? `Revenue (${currency})` : c.label}
                </button>
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {sorted.map((r) => (
            <tr key={r.key}>
              <td className="cva-route-name">{r.key}</td>
              <td className="num">{(r.clicks ?? 0).toLocaleString()}</td>
              <td className="num">
                <span className="cva-inline-bar" style={{ width: `${(r.conversions / max) * 100}%` }} aria-hidden />
                {r.conversions.toLocaleString()}
              </td>
              <td className="num">{formatRate(r.rate)}</td>
              <td className="num">{r.revenue[currency] != null ? formatMoney(r.revenue[currency], currency) : '–'}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
};

const TimeToConvert: React.FC<{ buckets: TimeToConvertBucket[] }> = ({ buckets }) => {
  if (!buckets.some((b) => b.clicks > 0)) return <Empty />;
  return (
    <div className="cva-chart">
      <ResponsiveContainer width="100%" height="100%">
        <BarChart data={buckets} margin={{ top: 20 }}>
          <CartesianGrid strokeDasharray="3 3" stroke="var(--border-secondary)" vertical={false} />
          <XAxis dataKey="bucket" {...AXIS} />
          <YAxis {...AXIS} width={40} allowDecimals={false} />
          <Tooltip content={<ChartTooltip format={(v: number) => `${v.toLocaleString()} clicks`} />} cursor={{ fill: 'var(--bg-tertiary)' }} />
          <Bar dataKey="clicks" name="Converting clicks" fill={SERIES} radius={[4, 4, 0, 0]} isAnimationActive={false}>
            <LabelList dataKey="clicks" position="top" fill="var(--text-secondary)" fontSize={11} />
          </Bar>
        </BarChart>
      </ResponsiveContainer>
    </div>
  );
};

// ---------------------------------------------------------------------------

const FILTERS: { key: keyof Segment; label: string; all: string }[] = [
  { key: 'routeId', label: 'Route', all: 'All routes' },
  { key: 'country', label: 'Country', all: 'All countries' },
  { key: 'device', label: 'Device', all: 'All devices' },
  { key: 'browser', label: 'Browser', all: 'All browsers' },
];

// The route list takes at most 100 IDs a request.
const ROUTE_PAGE = 100;
const ROUTE_SEARCH_PAGE = 20;
const ROUTE_SEARCH_DEBOUNCE_MS = 250;

// Dropdown menus are portalled to <body>, so they are outside the panel in the DOM.
const DROPDOWN_MENU = '.app-select-menu';

const keys = (rows: BreakdownRow[]) => rows.map((r) => r.key).filter(Boolean);

const ConversionAnalytics: React.FC<{ conversion: ConversionDto }> = ({ conversion }) => {
  const [days, setDays] = useState(30);
  const [segment, setSegment] = useState<Segment>({});
  const [currency, setCurrency] = useState(conversion.currency);
  const [data, setData] = useState<Data | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  // Bumped by the refresh button to fetch the same period again.
  const [reload, setReload] = useState(0);
  const [filtersOpen, setFiltersOpen] = useState(false);
  const filtersRef = useRef<HTMLDivElement>(null);
  const filtersToggleRef = useRef<HTMLButtonElement>(null);
  const filtersPanelRef = useRef<HTMLDivElement>(null);
  const [options, setOptions] = useState<Options>({ routeId: [], country: [], device: [], browser: [] });
  const [routeNames, setRouteNames] = useState<Record<string, string>>({});

  const draft = conversion.status === 'Draft';
  const segmented = Object.values(segment).some(Boolean);

  useEffect(() => {
    if (draft) return;
    let current = true;
    const params: ConversionStatsParams = { ...periodDates(days), ...segment };
    const get = <K extends Parameters<typeof apiService.conversions.stats>[2]>(kind: K) =>
      apiService.conversions.stats(conversion.workspaceId, conversion.id, kind, params);
    setLoading(true);
    Promise.all([
      get('summary'), get('timeseries'), get('funnel'), get('time-to-convert'),
      get('routes'), get('geographic'), get('devices'), get('browsers'), get('sources'),
    ])
      .then(([summary, timeseries, funnel, timeToConvert, routes, countries, devices, browsers, sources]) => {
        if (!current) return;
        setData({ summary, timeseries, funnel, timeToConvert, routes, countries, devices, browsers, sources });
        setError(null);
        // Filter choices come from unfiltered results, so they don't shrink
        // to the selected value.
        if (!Object.values(segment).some(Boolean)) {
          setOptions({ routeId: keys(routes), country: keys(countries), device: keys(devices), browser: keys(browsers) });
        }
      })
      .catch((err) => current && setError(errorMessage(err, 'Failed to load analytics.')))
      .finally(() => current && setLoading(false));
    return () => {
      current = false;
    };
  }, [conversion.workspaceId, conversion.id, days, segment, draft, reload]);

  // Route names are looked up for the routes on show, a page of IDs at a time,
  // so workspaces with many routes still get names rather than IDs.
  const requestedNames = useRef(new Set<string>());
  const addNames = useCallback(
    (routes: RouteDto[]) =>
      setRouteNames((names) => ({ ...names, ...Object.fromEntries(routes.filter((r) => r.id).map((r) => [r.id!, r.link])) })),
    []
  );
  useEffect(() => {
    if (!data) return;
    const wanted = [...data.routes.map((r) => r.key), ...options.routeId, ...(segment.routeId ? [segment.routeId] : [])];
    const missing = Array.from(new Set(wanted)).filter((id) => id !== UNKNOWN && !requestedNames.current.has(id));
    if (!missing.length) return;
    missing.forEach((id) => requestedNames.current.add(id));
    for (let i = 0; i < missing.length; i += ROUTE_PAGE) {
      const ids = missing.slice(i, i + ROUTE_PAGE);
      apiService.routes
        .list({ workspaceId: conversion.workspaceId, ids, pageSize: ROUTE_PAGE })
        .then((page) => addNames(page.data))
        .catch(() => ids.forEach((id) => requestedNames.current.delete(id)));
    }
  }, [data, options.routeId, segment.routeId, conversion.workspaceId, addNames]);

  // The Route filter searches the workspace's routes on the server.
  const [routeQuery, setRouteQuery] = useState('');
  const [routeResults, setRouteResults] = useState<string[] | null>(null);
  const [routeSearching, setRouteSearching] = useState(false);
  useEffect(() => {
    const q = routeQuery.trim();
    if (!q) {
      setRouteResults(null);
      setRouteSearching(false);
      return;
    }
    let current = true;
    setRouteSearching(true);
    const scope = conversion.routeIds;
    const timer = setTimeout(() => {
      apiService.routes
        .list({
          workspaceId: conversion.workspaceId,
          search: q,
          pageSize: ROUTE_SEARCH_PAGE,
          ids: scope && scope.length <= ROUTE_PAGE ? scope : undefined,
        })
        .then((page) => {
          if (!current) return;
          const found = page.data.filter((r) => r.id && (!scope || scope.includes(r.id)));
          addNames(found);
          setRouteResults(found.map((r) => r.id!));
        })
        .catch(() => current && setRouteResults([]))
        .finally(() => current && setRouteSearching(false));
    }, ROUTE_SEARCH_DEBOUNCE_MS);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [routeQuery, conversion.workspaceId, conversion.routeIds, addNames]);

  useEffect(() => {
    if (!filtersOpen) return;
    filtersPanelRef.current?.querySelector<HTMLElement>('button')?.focus();
    const onMouseDown = (e: MouseEvent) => {
      const target = e.target as Element;
      if (filtersRef.current?.contains(target) || target.closest?.(DROPDOWN_MENU)) return;
      setFiltersOpen(false);
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      // An open dropdown takes this Escape to close itself.
      if (document.querySelector(DROPDOWN_MENU)) return;
      setFiltersOpen(false);
      filtersToggleRef.current?.focus();
    };
    document.addEventListener('mousedown', onMouseDown);
    document.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('mousedown', onMouseDown);
      document.removeEventListener('keydown', onKeyDown);
    };
  }, [filtersOpen]);

  const routeName = useMemo(() => (id: string) => routeNames[id] ?? id, [routeNames]);
  const stepNames = useMemo(
    () => Object.fromEntries([...conversion.steps, ...conversion.archivedSteps].map((s) => [s.key, s.name])),
    [conversion]
  );

  if (draft) {
    return (
      <div className="cv-card">
        <Empty>Analytics start once the conversion is activated.</Empty>
      </div>
    );
  }
  if (!data) {
    return error ? <div className="alert alert-error">{error}</div> : <LoadingSpinner message="Loading analytics..." />;
  }

  const { summary } = data;
  const currencies = Array.from(
    new Set([conversion.currency, ...summary.current.currencies.map((c) => c.currency), ...summary.previous.currencies.map((c) => c.currency)])
  ).sort();
  const label = (key: keyof Segment, v: string) =>
    key === 'routeId' ? routeName(v) : key === 'country' ? countryLabel(v) : displayKey(v);
  const totalCountry = data.countries.reduce((n, r) => n + r.conversions, 0);

  return (
    <div className="cva">
      <div className="toolbar cva-toolbar">
        <div className="range-group" role="group" aria-label="Period">
          {PERIODS.map((p) => (
            <button key={p.days} className={`range-btn ${days === p.days ? 'active' : ''}`} aria-pressed={days === p.days} onClick={() => setDays(p.days)}>
              {p.label}
            </button>
          ))}
        </div>
        <RefreshButton onClick={() => setReload((n) => n + 1)} loading={loading} label="Refresh analytics" />
        {currencies.length > 1 && (
          <label className="cva-field">
            <span>Currency</span>
            <Dropdown compact value={currency} onChange={setCurrency} options={currencies.map((c) => ({ value: c, label: c }))} />
          </label>
        )}
        <div className="cva-filters-anchor" ref={filtersRef}>
          <button
            ref={filtersToggleRef}
            type="button"
            className="btn btn-sm btn-secondary cva-filters-toggle"
            aria-expanded={filtersOpen}
            aria-controls="cva-filters"
            onClick={() => setFiltersOpen((o) => !o)}
          >
            <SlidersHorizontal size={14} aria-hidden /> Filters{segmented ? ` (${Object.values(segment).filter(Boolean).length})` : ''}
          </button>
          <div id="cva-filters" ref={filtersPanelRef} className="cva-filters" role="dialog" aria-label="Filters" hidden={!filtersOpen}>
            {FILTERS.map((f) => {
              const values = Array.from(new Set([...options[f.key], ...(segment[f.key] ? [segment[f.key]!] : [])]));
              const remote = f.key === 'routeId';
              const choices =
                remote && routeResults
                  ? routeResults.map((v) => ({ value: v, label: label(f.key, v) }))
                  : [{ value: '', label: f.all }, ...values.map((v) => ({ value: v, label: label(f.key, v) }))];
              return (
                <label key={f.key} className="cva-field">
                  <span>{f.label}</span>
                  <Dropdown
                    compact
                    block
                    align="right"
                    searchable
                    searchPlaceholder={`Search ${f.all.slice(4)}`}
                    onSearch={remote ? setRouteQuery : undefined}
                    searching={remote && routeSearching}
                    value={segment[f.key] ?? ''}
                    onChange={(v) => setSegment((s) => ({ ...s, [f.key]: v || undefined }))}
                    options={choices}
                  />
                </label>
              );
            })}
            {segmented && (
              <button type="button" className="btn btn-sm btn-secondary cva-filters-clear" onClick={() => setSegment({})}>Clear</button>
            )}
          </div>
        </div>
      </div>

      <div className={`cva-body${loading ? ' content-refreshing' : ''}`} aria-busy={loading}>
      {error && <div className="alert alert-error">{error}</div>}
      {conversion.routeIds && conversion.routeIds.length > 0 && (
        <p className="cva-note">Figures cover this conversion's current routes for the whole period.</p>
      )}

      <KeyFigures summary={summary} currency={currency} days={days} />
      {summary.current.unattributed != null && summary.current.unattributed > 0 && (
        <p className="cva-note">
          {summary.current.unattributed.toLocaleString()} unattributed{' '}
          {summary.current.unattributed === 1 ? 'event' : 'events'}: counted in conversions and revenue, not in the rate, funnel or breakdowns.
        </p>
      )}

      <Trends series={data.timeseries} currency={currency} />

      <Card title="Funnel" desc="Clicks of the period reaching each step; the time is from the stage before">
        <Funnel funnel={data.funnel} stepNames={stepNames} />
      </Card>

      <div className="cva-grid">
        <Card title="Time to convert" desc="From click to conversion, per converting click">
          <TimeToConvert buckets={data.timeToConvert} />
        </Card>
        <Card title="Source" desc="Where conversions were reported from">
          <Sources rows={data.sources} />
        </Card>
      </div>

      <Card title="Routes" desc="By the day of the click">
        <RoutesTable rows={data.routes} currency={currency} routeName={routeName} />
      </Card>

      <div className="cva-grid">
        <Card title="Countries" desc="Conversions by the click's country">
          {totalCountry ? (
            <WorldMap
              valueLabel="Conversions"
              height={260}
              data={data.countries.filter((r) => r.conversions > 0 && r.key !== UNKNOWN).map((r) => ({
                name: r.key,
                clicks: r.conversions,
                percentage: (r.conversions / totalCountry) * 100,
              }))}
            />
          ) : <Empty />}
          <RankedBars rows={data.countries} label={countryLabel} limit={5} />
        </Card>
        <Card title="Devices">
          <RankedBars rows={data.devices} />
        </Card>
        <Card title="Browsers">
          <RankedBars rows={data.browsers} />
        </Card>
      </div>
      </div>
    </div>
  );
};

export default ConversionAnalytics;
