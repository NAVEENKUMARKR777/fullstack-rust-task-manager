import type { ReactNode } from "react";

export type BannerKind = "loading" | "error" | "success" | "empty" | "info";

interface StatusBannerProps {
  kind: BannerKind;
  children: ReactNode;
}

/** One component for every loading / error / empty / success message. */
export function StatusBanner({ kind, children }: StatusBannerProps) {
  return (
    <div className={`banner banner-${kind}`} role={kind === "error" ? "alert" : "status"}>
      {kind === "loading" && <span className="spinner" aria-hidden="true" />}
      <span>{children}</span>
    </div>
  );
}
