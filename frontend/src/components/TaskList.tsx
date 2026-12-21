import type { Task, TaskStatus } from "../api/types";
import { PriorityBadge, StatusBadge, statusLabel } from "./Badges";
import { StatusBanner } from "./StatusBanner";

const STATUSES: TaskStatus[] = ["todo", "in_progress", "done"];

interface TaskListProps {
  tasks: Task[];
  emptyMessage: string;
  showAssignee?: boolean;
  /** Enables checkboxes for picking tasks. */
  selectedIds?: ReadonlySet<string>;
  onToggleSelect?: (id: string) => void;
  /** Enables a status dropdown per row. */
  onStatusChange?: (task: Task, status: TaskStatus) => void;
  updatingId?: string | null;
}

export function TaskList({
  tasks,
  emptyMessage,
  showAssignee = true,
  selectedIds,
  onToggleSelect,
  onStatusChange,
  updatingId,
}: TaskListProps) {
  if (tasks.length === 0) return <StatusBanner kind="empty">{emptyMessage}</StatusBanner>;

  const selectable = Boolean(selectedIds && onToggleSelect);

  return (
    <div className="table-wrap">
      <table className="task-table">
        <thead>
          <tr>
            {selectable && <th aria-label="Select" />}
            <th>Title</th>
            <th>Priority</th>
            <th>Status</th>
            {showAssignee && <th>Assigned to</th>}
          </tr>
        </thead>
        <tbody>
          {tasks.map((task) => (
            <tr key={task.id} className={selectedIds?.has(task.id) ? "selected" : undefined}>
              {selectable && (
                <td>
                  <input
                    type="checkbox"
                    aria-label={`Select ${task.title}`}
                    checked={selectedIds!.has(task.id)}
                    onChange={() => onToggleSelect!(task.id)}
                  />
                </td>
              )}
              <td>
                <div className="task-title">{task.title}</div>
                {task.description && <div className="muted small">{task.description}</div>}
              </td>
              <td>
                <PriorityBadge priority={task.priority} />
              </td>
              <td>
                {onStatusChange ? (
                  <select
                    aria-label={`Status of ${task.title}`}
                    value={task.status}
                    disabled={updatingId === task.id}
                    onChange={(e) => onStatusChange(task, e.target.value as TaskStatus)}
                  >
                    {STATUSES.map((s) => (
                      <option key={s} value={s}>
                        {statusLabel(s)}
                      </option>
                    ))}
                  </select>
                ) : (
                  <StatusBadge status={task.status} />
                )}
              </td>
              {showAssignee && <td>{task.assigned_to ?? <span className="muted">Unassigned</span>}</td>}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
