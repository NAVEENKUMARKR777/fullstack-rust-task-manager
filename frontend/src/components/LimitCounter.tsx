interface LimitCounterProps {
  label: string;
  count: number;
  /** `null` means unlimited. */
  max: number | null;
}

/** "Tasks created: 5 / 5": progress towards an API-enforced limit. */
export function LimitCounter({ label, count, max }: LimitCounterProps) {
  const state = max === null ? "open" : count > max ? "over" : count === max ? "full" : "open";
  const note = { open: "", full: " · limit reached", over: " · over the limit" }[state];

  return (
    <span className={`badge limit limit-${state}`}>
      {label}: {count} / {max ?? "∞"}
      {note}
    </span>
  );
}
