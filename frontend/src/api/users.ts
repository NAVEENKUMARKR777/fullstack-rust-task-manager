import { apiRequest } from "./client";
import type { User } from "./types";

export function listUsers(token: string): Promise<User[]> {
  return apiRequest<User[]>("/users", { token });
}
