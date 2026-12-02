import { render, screen, fireEvent } from '@testing-library/react';
import Settings from './SettingsUnified';

const mockSetTheme = jest.fn();
let mockTheme = 'light';

jest.mock('../contexts/ThemeContext', () => ({
  useTheme: () => ({ theme: mockTheme, setTheme: mockSetTheme }),
}));

let mockPlan: any = null;
jest.mock('../contexts/WorkspaceContext', () => ({ useWorkspace: () => ({ plan: mockPlan }) }));

describe('SettingsUnified', () => {
  beforeEach(() => {
    mockSetTheme.mockClear();
    mockTheme = 'light';
    mockPlan = null;
  });

  it('shows the plan, its price, entitlements and usage including what is over the limit', () => {
    mockPlan = {
      plan: { id: 'p', key: 'pro', name: 'Pro', isDefault: false, entitlements: {}, price: { amountCents: 900, currency: 'EUR', interval: 'month' } },
      entitlements: { planKey: 'pro', values: { conversions: true, custom_domains: 1, workspaces: null, workspace_members: 20 } },
      usage: { custom_domains: { used: 1, suspended: 2 }, workspaces: { used: 4, suspended: 0 } },
    };
    render(<Settings />);
    expect(screen.getByText('Pro')).toBeInTheDocument();
    expect(screen.getByText(/€9\.00 \/ month/)).toBeInTheDocument();
    const row = (label: string) => screen.getByRole('row', { name: new RegExp(label) }).textContent;
    expect(row('Conversion tracking')).toContain('Included');
    expect(row('Custom domains')).toMatch(/1.*1.*2 suspended/);
    expect(row('^Workspaces')).toContain('Unlimited');
    expect(row('Workspace members')).toContain('20');
    expect(screen.getByText(/over your plan's limits/)).toBeInTheDocument();
  });

  it('says so when the plan cannot be loaded', () => {
    render(<Settings />);
    expect(screen.getByText('Your plan could not be loaded.')).toBeInTheDocument();
  });

  it('marks the active theme option and shows the current theme label', () => {
    mockTheme = 'dark';
    render(<Settings />);

    expect(screen.getByRole('button', { name: /dark/i }).className).toContain('active');
    expect(screen.getByRole('button', { name: /light/i }).className).not.toContain('active');
    expect(screen.getByText('Dark', { selector: 'strong' })).toBeInTheDocument();
  });

  it('calls setTheme when a theme option is clicked', () => {
    render(<Settings />);
    fireEvent.click(screen.getByRole('button', { name: /dark/i }));
    expect(mockSetTheme).toHaveBeenCalledWith('dark');

    fireEvent.click(screen.getByRole('button', { name: /light/i }));
    expect(mockSetTheme).toHaveBeenCalledWith('light');
  });

  it('links to the Keycloak account console for password and social login management', () => {
    render(<Settings />);

    const changePassword = screen.getByRole('link', { name: /change password/i });
    expect(changePassword).toHaveAttribute('href', expect.stringContaining('/realms/shortas-dev/account/#/security/signingin'));
    expect(changePassword).toHaveAttribute('target', '_blank');
    expect(changePassword).toHaveAttribute('rel', 'noopener noreferrer');

    const socialLogins = screen.getByRole('link', { name: /social logins/i });
    expect(socialLogins).toHaveAttribute('href', expect.stringContaining('/realms/shortas-dev/account/#/security/linked-accounts'));
  });
});
