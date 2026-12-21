import { createContext, useCallback, useContext, useMemo, useState, type ReactNode } from "react";
import { ApiError } from "../api/client";
import type { TokenResponse, User } from "../api/types";

interface Session {
  token: string;
  user: User;
  /** Epoch milliseconds. */
  expiresAt: number;
}

interface AuthContextValue {
  user: User | null;
  token: string | null;
  signIn: (response: TokenResponse) => void;
  signOut: () => void;
  /** Signs out when the API says the token is no longer valid (401). */
  handleAuthError: (error: unknown) => void;
}

const STORAGE_KEY = "task-manager.session";

function loadSession(): Session | null {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return null;
    const session = JSON.parse(raw) as Session;
    if (!session.token || session.expiresAt <= Date.now()) {
      localStorage.removeItem(STORAGE_KEY);
      return null;
    }
    return session;
  } catch {
    return null;
  }
}

const AuthContext = createContext<AuthContextValue | null>(null);

export function AuthProvider({ children }: { children: ReactNode }) {
  const [session, setSession] = useState<Session | null>(loadSession);

  const signIn = useCallback((response: TokenResponse) => {
    const next: Session = {
      token: response.access_token,
      user: response.user,
      expiresAt: Date.now() + response.expires_in * 1000,
    };
    localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
    setSession(next);
  }, []);

  const signOut = useCallback(() => {
    localStorage.removeItem(STORAGE_KEY);
    setSession(null);
  }, []);

  const handleAuthError = useCallback(
    (error: unknown) => {
      if (error instanceof ApiError && error.isUnauthorized) signOut();
    },
    [signOut],
  );

  const value = useMemo<AuthContextValue>(
    () => ({
      user: session?.user ?? null,
      token: session?.token ?? null,
      signIn,
      signOut,
      handleAuthError,
    }),
    [session, signIn, signOut, handleAuthError],
  );

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}

export function useAuth(): AuthContextValue {
  const ctx = useContext(AuthContext);
  if (!ctx) throw new Error("useAuth must be used inside <AuthProvider>");
  return ctx;
}

/** For pages behind <RequireAuth>, where a session is guaranteed. */
export function useSession(): { user: User; token: string } & Omit<AuthContextValue, "user" | "token"> {
  const auth = useAuth();
  if (!auth.user || !auth.token) throw new Error("useSession requires a signed-in user");
  return { ...auth, user: auth.user, token: auth.token };
}
