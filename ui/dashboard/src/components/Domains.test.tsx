import { render, screen, fireEvent, waitFor, within } from '@testing-library/react';
import Domains from './Domains';
import { apiService } from '../services/api';

jest.mock('../services/api', () => ({
  apiService: { domains: { list: jest.fn(), delete: jest.fn(), listConversions: jest.fn(), getDnsConfig: jest.fn() } },
}));
const mockShowConfirm = jest.fn();
jest.mock('../contexts/AlertContext', () => ({
  useAlert: () => ({ showToast: jest.fn(), showConfirm: mockShowConfirm }),
}));

const api = apiService.domains as jest.Mocked<typeof apiService.domains>;

async function remove(confirmed: boolean) {
  mockShowConfirm.mockResolvedValue(confirmed);
  render(<Domains />);
  await screen.findByText('go.example.com');
  fireEvent.click(screen.getByTitle(/delete/i));
  await waitFor(() => expect(mockShowConfirm).toHaveBeenCalled());
  return mockShowConfirm.mock.calls[0][0];
}

describe('removing a domain', () => {
  beforeEach(() => {
    jest.resetAllMocks();
    api.list.mockResolvedValue({
      data: [{ id: 'd1', name: 'go.example.com', ownerId: 'u', verificationStatus: 'Verified', verificationReason: '' }],
      pagination: { page: 1, pageSize: 100, totalCount: 1, totalPages: 1 },
    });
  });

  it('lists affected conversions and keeps the domain when declined', async () => {
    api.listConversions.mockResolvedValue([{ name: 'Purchase' }, { name: 'Signup' }] as any);
    expect(await remove(false)).toContain('These conversions will stop receiving events: Purchase, Signup.');
    expect(api.listConversions).toHaveBeenCalledWith('d1');
    expect(api.delete).not.toHaveBeenCalled();
  });

  it('does not mention conversions when there are none', async () => {
    api.listConversions.mockResolvedValue([]);
    expect(await remove(true)).not.toContain('onversions');
    await waitFor(() => expect(api.delete).toHaveBeenCalledWith('d1'));
  });

  it('says so when they cannot be checked', async () => {
    jest.spyOn(console, 'error').mockImplementation(() => {});
    api.listConversions.mockRejectedValue(new Error('x'));
    expect(await remove(false)).toContain('could not be checked');
  });
});

describe('DNS instructions', () => {
  const VALUE = 'shortas-verify=0123456789abcdef0123456789abcdef';
  const writeText = jest.fn();

  function listDomains(domains: object[]) {
    api.list.mockResolvedValue({
      data: domains,
      pagination: { page: 1, pageSize: 100, totalCount: domains.length, totalPages: 1 },
    } as any);
  }

  const domain = (extra: object = {}) => ({
    id: 'd1', name: 'go.example.com', ownerId: 'u', verificationStatus: 'Pending', verificationReason: 'not_checked', ...extra,
  });

  /** Opens the DNS panel and returns the TXT record section. */
  async function openTxtSection() {
    render(<Domains />);
    await screen.findByText('go.example.com');
    fireEvent.click(screen.getByText('DNS Configuration Instructions'));
    const heading = await screen.findByText('1. Ownership Verification (TXT Record)');
    return within(heading.closest('.dom-dns-section') as HTMLElement);
  }

  beforeEach(() => {
    jest.resetAllMocks();
    Object.assign(navigator, { clipboard: { writeText } });
    api.getDnsConfig.mockResolvedValue({
      txtRecordName: '_shortas-domain-challenge', allowedIpv4: ['203.0.113.10'], allowedIpv6: [],
    });
  });

  it('shows and copies the stored challenge value, not the domain ID', async () => {
    listDomains([domain({ txtChallengeValue: VALUE })]);
    const txt = await openTxtSection();

    expect(txt.getByText('_shortas-domain-challenge.go.example.com')).toBeInTheDocument();
    expect(txt.getByText(VALUE)).toBeInTheDocument();
    expect(txt.queryByText('d1')).not.toBeInTheDocument();

    const [copyName, copyValue] = txt.getAllByTitle('Copy');
    fireEvent.click(copyName);
    expect(writeText).toHaveBeenLastCalledWith('_shortas-domain-challenge.go.example.com');
    fireEvent.click(copyValue);
    expect(writeText).toHaveBeenLastCalledWith(VALUE);
  });

  it('asks to re-add a domain that has no challenge value', async () => {
    listDomains([domain()]);
    const txt = await openTxtSection();

    expect(txt.getByText('Remove and re-add this domain to get its verification record')).toBeInTheDocument();
    // Only the record name can be copied; never the domain ID.
    expect(txt.getAllByTitle('Copy')).toHaveLength(1);
    expect(txt.queryByText('d1')).not.toBeInTheDocument();
  });

  it('shows no DNS instructions for a shared domain', async () => {
    listDomains([domain({ isShared: true, verificationStatus: 'Verified', verificationReason: 'shared_domain' })]);
    render(<Domains />);
    await screen.findByText('go.example.com');

    expect(screen.queryByText('DNS Configuration Instructions')).not.toBeInTheDocument();
  });

  it('explains the shared_domain reason', async () => {
    listDomains([domain({ verificationStatus: 'Failed', verificationReason: 'shared_domain' })]);
    render(<Domains />);
    expect(await screen.findByText('Shared domain')).toBeInTheDocument();
  });
});
