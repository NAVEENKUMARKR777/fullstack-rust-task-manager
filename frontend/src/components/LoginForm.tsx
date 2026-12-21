import { useState, type FormEvent } from "react";
import { StatusBanner } from "./StatusBanner";

export const DEMO_ACCOUNTS = [
  { label: "Admin", email: "admin@example.com", password: "Admin@12345" },
  { label: "James Bond", email: "jamesbond@example.com", password: "Bond@007007" },
] as const;

interface LoginFormProps {
  onSubmit: (email: string, password: string) => void;
  submitting: boolean;
  error: string | null;
}

export function LoginForm({ onSubmit, submitting, error }: LoginFormProps) {
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    onSubmit(email, password);
  };

  return (
    <form className="card" onSubmit={handleSubmit}>
      <h2>Sign in</h2>
      <p className="muted">Step 1 of 2: email and password.</p>

      <div className="quick-fill">
        <span className="muted">Demo accounts:</span>
        {DEMO_ACCOUNTS.map((account) => (
          <button
            key={account.email}
            type="button"
            className="link"
            onClick={() => {
              setEmail(account.email);
              setPassword(account.password);
            }}
          >
            {account.label}
          </button>
        ))}
      </div>

      <label>
        Email
        <input
          type="email"
          autoComplete="username"
          value={email}
          onChange={(e) => setEmail(e.target.value)}
          required
        />
      </label>
      <label>
        Password
        <input
          type="password"
          autoComplete="current-password"
          value={password}
          onChange={(e) => setPassword(e.target.value)}
          required
        />
      </label>

      {error && <StatusBanner kind="error">{error}</StatusBanner>}

      <button type="submit" disabled={submitting}>
        {submitting ? "Checking…" : "Continue"}
      </button>
    </form>
  );
}
