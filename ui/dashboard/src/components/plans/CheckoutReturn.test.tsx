import { act, render, screen } from '@testing-library/react';
import { MemoryRouter, Route, Routes, useLocation } from 'react-router-dom';
import CheckoutReturn, { CONFIRM_POLL_MS, CONFIRM_TIMEOUT_MS } from './CheckoutReturn';
import { apiService } from '../../services/api';

jest.mock('../../services/api', () => ({ apiService: { plans: { mine: jest.fn() } } }));
const mine = apiService.plans.mine as jest.Mock;

const free = { plan: { key: 'free' }, billing: { enabled: true, purchasable: ['pro'], subscription: null } };
const pro = {
  plan: { key: 'pro' },
  billing: {
    enabled: true,
    purchasable: ['pro'],
    subscription: { status: 'active', planKey: 'pro', givesAccess: true, currentPeriodEnd: null, cancelAtPeriodEnd: false },
  },
};

let search = '';
const Search = () => {
  search = useLocation().search;
  return null;
};

function mountAt(url: string, onConfirmed = jest.fn()) {
  render(
    <MemoryRouter initialEntries={[url]}>
      <Routes>
        <Route path="/settings" element={<><CheckoutReturn onConfirmed={onConfirmed} /><Search /></>} />
      </Routes>
    </MemoryRouter>
  );
  return onConfirmed;
}

/** Let pending promises settle, then move the clock. */
async function advance(ms: number) {
  await act(async () => {
    jest.advanceTimersByTime(ms);
    await Promise.resolve();
  });
}

beforeEach(() => {
  jest.useFakeTimers();
  mine.mockReset();
});
afterEach(() => jest.useRealTimers());

describe('CheckoutReturn', () => {
  it('renders nothing without a checkout id', () => {
    mountAt('/settings');
    expect(screen.queryByRole('status')).toBeNull();
    expect(mine).not.toHaveBeenCalled();
  });

  it('syncs until the subscription gives access, then confirms and cleans the URL', async () => {
    mine.mockResolvedValueOnce(free).mockResolvedValueOnce(free).mockResolvedValue(pro);
    const onConfirmed = mountAt('/settings?checkout=c_1');
    expect(screen.getByRole('status')).toHaveTextContent('Confirming your payment…');

    await advance(0);
    await advance(CONFIRM_POLL_MS);
    await advance(CONFIRM_POLL_MS);

    expect(screen.getByRole('status')).toHaveTextContent("Payment confirmed. You're on Pro.");
    expect(onConfirmed).toHaveBeenCalledTimes(1);
    expect(mine).toHaveBeenCalledTimes(3);
    expect(mine).toHaveBeenCalledWith({ sync: true });
    expect(search).toBe('');
  });

  it('keeps trying through errors and gives up after about a minute', async () => {
    mine.mockImplementation(() => Promise.reject(new Error('down')));
    const onConfirmed = mountAt('/settings?checkout=c_1');
    for (let t = 0; t <= CONFIRM_TIMEOUT_MS + CONFIRM_POLL_MS; t += CONFIRM_POLL_MS) {
      await advance(CONFIRM_POLL_MS);
    }
    expect(screen.getByRole('status')).toHaveTextContent("We haven't received confirmation of your payment yet");
    const calls = mine.mock.calls.length;
    await advance(CONFIRM_POLL_MS * 5);
    expect(mine.mock.calls.length).toBe(calls);
    expect(onConfirmed).not.toHaveBeenCalled();
    expect(search).toBe('?checkout=c_1');
  });
});
