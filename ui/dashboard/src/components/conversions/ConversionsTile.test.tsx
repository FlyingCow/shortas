import { render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import ConversionsTile from './ConversionsTile';
import { apiService, WorkspaceConversionSummary } from '../../services/api';

jest.mock('../../services/api', () => ({
  apiService: { conversions: { workspaceSummary: jest.fn() } },
}));

const workspaceSummary = apiService.conversions.workspaceSummary as jest.Mock;

const item = (id: string, name: string, conversions: number, rate: number | null) => ({
  conversion: { id, name, status: 'Active', currency: 'EUR' },
  summary: {
    current: { conversions, clicks: 0, convertingClicks: 0, rate, currencies: [], unattributed: 0 },
    previous: { conversions: 0, clicks: 0, convertingClicks: 0, rate: null, currencies: [], unattributed: 0 },
    incompleteFrom: '2026-03-01',
  },
});

const show = (canManage = true) =>
  render(
    <MemoryRouter>
      <ConversionsTile workspaceId="w1" from="2026-03-01" to="2026-03-07" periodLabel="7d" canManage={canManage} />
    </MemoryRouter>
  );

beforeEach(() => jest.clearAllMocks());

test('shows conversions, revenue per currency and the busiest conversions', async () => {
  const data: WorkspaceConversionSummary = {
    current: { conversions: 12, revenue: { EUR: '300.5', USD: '20' } },
    previous: { conversions: 6, revenue: {} },
    items: [item('a', 'Signup', 2, 0.1), item('b', 'Purchase', 10, 0.05)] as any,
  };
  workspaceSummary.mockResolvedValue(data);
  show();
  expect(await screen.findByText('12')).toBeInTheDocument();
  expect(screen.getByText('+100% vs prior 7d')).toBeInTheDocument();
  expect(screen.getByText('€300.50')).toBeInTheDocument();
  expect(screen.getByText('$20.00')).toBeInTheDocument();
  const links = screen.getAllByRole('link').filter((l) => l.getAttribute('href')?.startsWith('/conversions/'));
  expect(links.map((l) => l.textContent)).toEqual(['Purchase', 'Signup']);
  expect(workspaceSummary).toHaveBeenCalledWith('w1', { from: '2026-03-01', to: '2026-03-07' });
});

test('without conversions, offers to create one', async () => {
  workspaceSummary.mockResolvedValue({ current: { conversions: 0, revenue: {} }, previous: { conversions: 0, revenue: {} }, items: [] });
  show();
  expect(await screen.findByRole('link', { name: 'Create a conversion' })).toHaveAttribute('href', '/conversions/new');
});

test('members, who cannot create one, are sent to the list', async () => {
  workspaceSummary.mockResolvedValue({ current: { conversions: 0, revenue: {} }, previous: { conversions: 0, revenue: {} }, items: [] });
  show(false);
  expect(await screen.findByRole('link', { name: 'View conversions' })).toHaveAttribute('href', '/conversions');
});

test('says so when the figures are unavailable', async () => {
  workspaceSummary.mockRejectedValue(new Error('down'));
  show();
  expect(await screen.findByText('Conversions are unavailable right now.')).toBeInTheDocument();
});
