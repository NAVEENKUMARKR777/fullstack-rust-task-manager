import type { ReactNode } from "react";
import { Navigate, useLocation } from "react-router-dom";
import type { Role } from "../api/types";
import { useAuth } from "./AuthContext";

interface RequireAuthProps {
  role?: Role;
  children: ReactNode;
}

/** Client-side route guard. The API enforces the real permissions. */
export function RequireAuth({ role, children }: RequireAuthProps) {
  const { user } = useAuth();
  const location = useLocation();

  if (!user) return <Navigate to="/login" replace state={{ from: location.pathname }} />;
  if (role && user.role !== role) return <Navigate to={homePathFor(user.role)} replace />;
  return <>{children}</>;
}

export function homePathFor(role: Role): string {
  return role === "admin" ? "/admin" : "/my-tasks";
}
