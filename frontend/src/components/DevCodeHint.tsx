import { useState } from "react";
import { errorMessage } from "../api/client";
import { latestEmail } from "../api/dev";
import type { EmailLog } from "../api/types";
import { StatusBanner } from "./StatusBanner";

interface DevCodeHintProps {
  email: string;
  onUseCode: (code: string) => void;
}

/**
 * Development helper: reads the "sent" email from GET /dev/email-logs/latest,
 * standing in for the user's inbox.
 */
export function DevCodeHint({ email, onUseCode }: DevCodeHintProps) {
  const [log, setLog] = useState<EmailLog | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const fetchEmail = async () => {
    setLoading(true);
    setError(null);
    try {
      setLog(await latestEmail(email));
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="dev-box">
      <div className="dev-box-header">
        <strong>Dev mailbox</strong>
        <button type="button" className="secondary" onClick={fetchEmail} disabled={loading}>
          {loading ? "Opening…" : "Open latest email"}
        </button>
      </div>
      {error && <StatusBanner kind="error">{error}</StatusBanner>}
      {log && (
        <div className="email-preview">
          <div className="muted">
            To: {log.to_email} · {new Date(log.created_at).toLocaleTimeString()}
          </div>
          <div className="muted">Subject: {log.subject}</div>
          <pre>{log.body}</pre>
          {log.verification_code && (
            <button type="button" onClick={() => onUseCode(log.verification_code!)}>
              Use code {log.verification_code}
            </button>
          )}
        </div>
      )}
    </div>
  );
}
