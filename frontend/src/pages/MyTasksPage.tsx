import { useCallback, useEffect, useRef, useState } from "react";
import { errorMessage } from "../api/client";
import { createTask, updateTask, viewMyTasks } from "../api/tasks";
import type { CreateTaskInput, MyTasksResponse, Task, TaskStatus } from "../api/types";
import { useSession } from "../auth/AuthContext";
import { CacheBadge } from "../components/Badges";
import { StatusBanner } from "../components/StatusBanner";
import { TaskForm } from "../components/TaskForm";
import { TaskList } from "../components/TaskList";

export function MyTasksPage() {
  const { token, user, handleAuthError } = useSession();

  const [data, setData] = useState<MyTasksResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [updatingId, setUpdatingId] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      setData(await viewMyTasks(token));
    } catch (e) {
      handleAuthError(e);
      setError(errorMessage(e));
    } finally {
      setLoading(false);
    }
  }, [token, handleAuthError]);

  // Load once on mount. Guarded so React StrictMode's double effect in dev
  // does not make the first visible response a cache hit.
  const loadedOnce = useRef(false);
  useEffect(() => {
    if (loadedOnce.current) return;
    loadedOnce.current = true;
    void load();
  }, [load]);

  const handleStatusChange = async (task: Task, status: TaskStatus) => {
    setUpdatingId(task.id);
    setError(null);
    try {
      await updateTask(token, task.id, { status });
      // The update invalidated our cache entry, so this reload shows cache.hit = false.
      await load();
    } catch (e) {
      handleAuthError(e);
      setError(errorMessage(e));
    } finally {
      setUpdatingId(null);
    }
  };

  // Staff users see this form too: the API answers 403 and the form says why.
  const handleCreate = (input: CreateTaskInput) => createTask(token, input);

  return (
    <div className="page grid">
      <section className="card wide">
        <div className="card-header">
          <div>
            <h2>My assigned tasks</h2>
            <p className="muted">
              {user.full_name} · {user.email}
            </p>
          </div>
          <button type="button" className="secondary" onClick={() => void load()} disabled={loading}>
            {loading ? "Loading…" : "Refresh"}
          </button>
        </div>

        {data && (
          <div className="summary">
            <span>
              Total assigned: <strong>{data.summary.total_assigned_tasks}</strong>
            </span>
            <CacheBadge hit={data.cache.hit} />
          </div>
        )}

        {loading && !data && <StatusBanner kind="loading">Loading your tasks…</StatusBanner>}
        {error && <StatusBanner kind="error">{error}</StatusBanner>}
        {data && (
          <TaskList
            tasks={data.tasks}
            showAssignee
            emptyMessage="No tasks are assigned to you yet."
            onStatusChange={handleStatusChange}
            updatingId={updatingId}
          />
        )}

        {data && (
          <details className="raw-json">
            <summary>Raw API response (GET /tasks/view-my-tasks)</summary>
            <pre>{JSON.stringify(data, null, 2)}</pre>
          </details>
        )}
      </section>

      {user.role !== "admin" && (
        <TaskForm
          onCreate={handleCreate}
          title="Create a task"
          hint="Only admins can create tasks. Try it to see how the API responds for your role."
        />
      )}
    </div>
  );
}
