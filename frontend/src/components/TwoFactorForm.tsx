import { useState, type FormEvent } from "react";
import { DevCodeHint } from "./DevCodeHint";
import { StatusBanner } from "./StatusBanner";

interface TwoFactorFormProps {
  email: string;
  expiresAt: string;
  onSubmit: (code: string) => void;
  onBack: () => void;
  submitting: boolean;
  error: string | null;
  showDevMailbox: boolean;
}

export function TwoFactorForm({
  email,
  expiresAt,
  onSubmit,
  onBack,
  submitting,
  error,
  showDevMailbox,
}: TwoFactorFormProps) {
  const [code, setCode] = useState("");

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    onSubmit(code.trim());
  };

  return (
    <form className="card" onSubmit={handleSubmit}>
      <h2>Verify it's you</h2>
      <p className="muted">
        Step 2 of 2: we emailed a 6-digit code to <strong>{email}</strong>. It expires at{" "}
        {new Date(expiresAt).toLocaleTimeString()} and works once.
      </p>

      <label>
        Verification code
        <input
          inputMode="numeric"
          autoComplete="one-time-code"
          pattern="\d{6}"
          maxLength={6}
          placeholder="123456"
          value={code}
          onChange={(e) => setCode(e.target.value.replace(/\D/g, ""))}
          required
        />
      </label>

      {error && <StatusBanner kind="error">{error}</StatusBanner>}

      <div className="row">
        <button type="submit" disabled={submitting || code.length !== 6}>
          {submitting ? "Verifying…" : "Verify and sign in"}
        </button>
        <button type="button" className="secondary" onClick={onBack} disabled={submitting}>
          Back
        </button>
      </div>

      {showDevMailbox && <DevCodeHint email={email} onUseCode={setCode} />}
    </form>
  );
}
