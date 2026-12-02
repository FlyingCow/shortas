import { renderHook } from '@testing-library/react';
import { useEntitlement, useWorkspaceSuspended } from './useEntitlement';

let mockState: any = {};
jest.mock('../contexts/WorkspaceContext', () => ({ useWorkspace: () => mockState }));

const values = { conversions: false, custom_domains: 2, workspaces: 1, workspace_members: null };

describe('useEntitlement', () => {
  it('locks nothing before entitlements load', () => {
    mockState = { entitlements: null, plan: null };
    const { result } = renderHook(() => useEntitlement('conversions'));
    expect(result.current).toMatchObject({ loaded: false, locked: false });
  });

  it('reads workspace keys from the Owner and own keys from the user plan', () => {
    mockState = {
      entitlements: { entitlements: { values: { ...values, conversions: true } }, memberUsage: { used: 7, suspended: 0 }, suspended: true },
      plan: { entitlements: { values }, usage: { custom_domains: { used: 2, suspended: 0 }, workspaces: { used: 0, suspended: 0 } } },
    };
    expect(renderHook(() => useEntitlement('conversions')).result.current.locked).toBe(false);
    expect(renderHook(() => useEntitlement('workspace_members')).result.current).toMatchObject({ locked: false, used: 7 });
    expect(renderHook(() => useEntitlement('custom_domains')).result.current).toMatchObject({ locked: true, used: 2, value: 2 });
    expect(renderHook(() => useEntitlement('workspaces')).result.current.locked).toBe(false);
    expect(renderHook(() => useWorkspaceSuspended()).result.current).toBe(true);
  });
});
