import { apiRequest } from "./client";
import type { LoginResponse, TokenResponse } from "./types";

/** Step 1: email + password. Returns a 2FA challenge, never a token. */
export function login(email: string, password: string): Promise<LoginResponse> {
  return apiRequest<LoginResponse>("/auth/login", {
    method: "POST",
    body: { email, password },
  });
}

/** Step 2: exchange the emailed code for a JWT. */
export function verifyTwoFactor(loginChallengeId: string, code: string): Promise<TokenResponse> {
  return apiRequest<TokenResponse>("/auth/verify-2fa", {
    method: "POST",
    body: { login_challenge_id: loginChallengeId, code },
  });
}
