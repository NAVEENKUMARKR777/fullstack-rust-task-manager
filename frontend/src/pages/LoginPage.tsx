import { useState } from "react";
import { Navigate, useNavigate } from "react-router-dom";
import { login, verifyTwoFactor } from "../api/auth";
import { errorMessage } from "../api/client";
import type { LoginResponse } from "../api/types";
import { useAuth } from "../auth/AuthContext";
import { homePathFor } from "../auth/RequireAuth";
import { DemoTools } from "../components/DemoTools";
import { LoginForm } from "../components/LoginForm";
import { TwoFactorForm } from "../components/TwoFactorForm";
import { SHOW_DEV_TOOLS } from "../config";

interface PendingChallenge extends LoginResponse {
  email: string;
}

export function LoginPage() {
  const { user, signIn } = useAuth();
  const navigate = useNavigate();
  const [challenge, setChallenge] = useState<PendingChallenge | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (user) return <Navigate to={homePathFor(user.role)} replace />;

  const handleCredentials = async (email: string, password: string) => {
    setSubmitting(true);
    setError(null);
    try {
      const response = await login(email, password);
      setChallenge({ ...response, email: email.trim().toLowerCase() });
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setSubmitting(false);
    }
  };

  const handleCode = async (code: string) => {
    if (!challenge) return;
    setSubmitting(true);
    setError(null);
    try {
      const response = await verifyTwoFactor(challenge.login_challenge_id, code);
      signIn(response);
      navigate(homePathFor(response.user.role), { replace: true });
    } catch (e) {
      setError(errorMessage(e));
      setSubmitting(false);
    }
  };

  const restart = () => {
    setChallenge(null);
    setError(null);
  };

  return (
    <div className="page narrow">
      {challenge ? (
        <TwoFactorForm
          email={challenge.email}
          expiresAt={challenge.expires_at}
          onSubmit={handleCode}
          onBack={restart}
          submitting={submitting}
          error={error}
          showDevMailbox={SHOW_DEV_TOOLS}
        />
      ) : (
        <LoginForm onSubmit={handleCredentials} submitting={submitting} error={error} />
      )}
      {SHOW_DEV_TOOLS && !challenge && <DemoTools />}
    </div>
  );
}
