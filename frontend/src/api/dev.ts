// Development-only endpoints (enabled when the API runs with APP_ENV=development).

import { apiRequest } from "./client";
import type { EmailLog, SeedResponse } from "./types";

export function seedUsers(): Promise<SeedResponse> {
  return apiRequest<SeedResponse>("/seed/users", { method: "POST" });
}

export function latestEmail(email: string): Promise<EmailLog> {
  return apiRequest<EmailLog>(`/dev/email-logs/latest?email=${encodeURIComponent(email)}`);
}

export function resetDemoData(): Promise<{ message: string }> {
  return apiRequest<{ message: string }>("/dev/reset", { method: "POST" });
}
