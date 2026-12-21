import type { TaskPriority, TaskStatus } from "../api/types";

const STATUS_LABELS: Record<TaskStatus, string> = {
  todo: "To do",
  in_progress: "In progress",
  done: "Done",
};

export function statusLabel(status: TaskStatus): string {
  return STATUS_LABELS[status];
}

export function PriorityBadge({ priority }: { priority: TaskPriority }) {
  return <span className={`badge priority-${priority}`}>{priority}</span>;
}

export function StatusBadge({ status }: { status: TaskStatus }) {
  return <span className={`badge status-${status}`}>{statusLabel(status)}</span>;
}

export function CacheBadge({ hit }: { hit: boolean }) {
  return (
    <span className={`badge ${hit ? "cache-hit" : "cache-miss"}`} title="cache.hit from the API">
      cache.hit = {String(hit)} · {hit ? "served from Redis" : "loaded from PostgreSQL"}
    </span>
  );
}
