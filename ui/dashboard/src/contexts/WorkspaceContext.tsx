import React, { createContext, useContext, useState, useEffect, useCallback, ReactNode } from 'react';
import { apiService, PlanSummaryDto, WorkspaceDto, WorkspaceEntitlementsDto } from '../services/api';
import { onUpgradeRequired } from '../utils/plans';

const STORAGE_KEY = 'shortas.currentWorkspaceId';

interface WorkspaceContextType {
  workspaces: WorkspaceDto[];
  loading: boolean;
  /** null only while workspaces are still loading, or the user has none. */
  currentWorkspaceId: string | null;
  setCurrentWorkspaceId: (id: string) => void;
  refreshWorkspaces: () => Promise<void>;
  /** What the current workspace's Owner's plan allows; null until loaded. */
  entitlements: WorkspaceEntitlementsDto | null;
  /** The signed-in user's own plan and usage; null until loaded. */
  plan: PlanSummaryDto | null;
  /** Reload both, e.g. after the API refused something for the plan. */
  refreshEntitlements: () => Promise<void>;
}

const WorkspaceContext = createContext<WorkspaceContextType | undefined>(undefined);

interface WorkspaceProviderProps {
  children: ReactNode;
}

export const WorkspaceProvider: React.FC<WorkspaceProviderProps> = ({ children }) => {
  const [workspaces, setWorkspaces] = useState<WorkspaceDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [currentWorkspaceId, setCurrentWorkspaceIdState] = useState<string | null>(null);

  const setCurrentWorkspaceId = useCallback((id: string) => {
    setCurrentWorkspaceIdState(id);
    localStorage.setItem(STORAGE_KEY, id);
  }, []);

  const refreshWorkspaces = useCallback(async () => {
    try {
      setLoading(true);
      const data = await apiService.workspaces.list();
      setWorkspaces(data);

      // Reconcile the persisted selection against what's actually available:
      // keep a still-valid selection, or fall back to the user's first
      // (usually their auto-created Personal) workspace otherwise.
      const stored = localStorage.getItem(STORAGE_KEY);
      if (stored && data.some((ws) => ws.id === stored)) {
        setCurrentWorkspaceIdState(stored);
      } else {
        setCurrentWorkspaceIdState(data[0]?.id ?? null);
      }
    } catch (err) {
      console.error('Failed to load workspaces:', err);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { refreshWorkspaces(); }, [refreshWorkspaces]);

  const [entitlements, setEntitlements] = useState<WorkspaceEntitlementsDto | null>(null);
  const [plan, setPlan] = useState<PlanSummaryDto | null>(null);

  // Display only: the API enforces. When these fail to load nothing is shown
  // as locked, and the API's 402 still carries the upgrade hint.
  const refreshEntitlements = useCallback(async () => {
    const [mine, forWorkspace] = await Promise.allSettled([
      Promise.resolve().then(() => apiService.plans.mine()),
      Promise.resolve().then(() => (currentWorkspaceId ? apiService.plans.forWorkspace(currentWorkspaceId) : null)),
    ]);
    setPlan(mine.status === 'fulfilled' ? mine.value : null);
    setEntitlements(forWorkspace.status === 'fulfilled' ? forWorkspace.value : null);
  }, [currentWorkspaceId]);

  useEffect(() => {
    setEntitlements(null);
    refreshEntitlements();
  }, [refreshEntitlements]);

  // A 402 means what we show is stale (a downgrade, or a limit reached).
  useEffect(() => onUpgradeRequired(() => { refreshEntitlements(); }), [refreshEntitlements]);

  const value: WorkspaceContextType = {
    workspaces,
    loading,
    currentWorkspaceId,
    setCurrentWorkspaceId,
    refreshWorkspaces,
    entitlements,
    plan,
    refreshEntitlements,
  };

  return (
    <WorkspaceContext.Provider value={value}>
      {children}
    </WorkspaceContext.Provider>
  );
};

export const useWorkspace = (): WorkspaceContextType => {
  const context = useContext(WorkspaceContext);
  if (context === undefined) {
    throw new Error('useWorkspace must be used within a WorkspaceProvider');
  }
  return context;
};
