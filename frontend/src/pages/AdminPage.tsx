import { useCallback, useEffect, useMemo, useState } from "react";
import { errorMessage } from "../api/client";
import { assignTasks, createTask, getTaskLimits, listAllTasks, updateTask } from "../api/tasks";
import type { CreateTaskInput, Task, TaskLimits, TaskStatus, User } from "../api/types";
import { listUsers } from "../api/users";
import { useSession } from "../auth/AuthContext";
import { LimitCounter } from "../components/LimitCounter";
import { StatusBanner, type BannerKind } from "../components/StatusBanner";
import { TaskForm } from "../components/TaskForm";
import { TaskList } from "../components/TaskList";

type Feedback = { kind: BannerKind; message: string } | null;

export function AdminPage() {
  const { token, handleAuthError } = useSession();

  const [tasks, setTasks] = useState<Task[]>([]);
  const [users, setUsers] = useState<User[]>([]);
  const [limits, setLimits] = useState<TaskLimits | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);

  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [assignee, setAssignee] = useState("");
  const [assigning, setAssigning] = useState(false);
  const [feedback, setFeedback] = useState<Feedback>(null);
  const [updatingId, setUpdatingId] = useState<string | null>(null);

  const staff = useMemo(() => users.filter((u) => u.role === "staff"), [users]);
  const assigneeName = users.find((u) => u.email === assignee)?.full_name ?? assignee;
  const assigneeTaskCount = tasks.filter((t) => t.assigned_to === assignee).length;

  const load = useCallback(async () => {
    setLoadError(null);
    try {
      const [allTasks, allUsers, taskLimits] = await Promise.all([
        listAllTasks(token),
        listUsers(token),
        getTaskLimits(token),
      ]);
      setTasks(allTasks);
      setUsers(allUsers);
      setLimits(taskLimits);
    } catch (e) {
      handleAuthError(e);
      setLoadError(errorMessage(e));
    } finally {
      setLoading(false);
    }
  }, [token, handleAuthError]);

  useEffect(() => {
    void load();
  }, [load]);

  // Default the assignee to the first staff user (James Bond).
  useEffect(() => {
    if (!assignee && staff.length > 0) setAssignee(staff[0].email);
  }, [staff, assignee]);

  const handleCreate = async (input: CreateTaskInput) => {
    const task = await createTask(token, input);
    setTasks((prev) => [...prev, task]);
    return task;
  };

  const toggleSelect = (id: string) => {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const handleAssign = async () => {
    if (selected.size === 0 || !assignee) return;
    setAssigning(true);
    setFeedback({ kind: "loading", message: "Assigning…" });
    try {
      const result = await assignTasks(token, [...selected], assignee);
      setFeedback({ kind: "success", message: result.message });
      setSelected(new Set());
      await load();
    } catch (e) {
      handleAuthError(e);
      setFeedback({ kind: "error", message: errorMessage(e) });
    } finally {
      setAssigning(false);
    }
  };

  const handleStatusChange = async (task: Task, status: TaskStatus) => {
    setUpdatingId(task.id);
    try {
      const updated = await updateTask(token, task.id, { status });
      setTasks((prev) => prev.map((t) => (t.id === updated.id ? updated : t)));
    } catch (e) {
      handleAuthError(e);
      setFeedback({ kind: "error", message: errorMessage(e) });
    } finally {
      setUpdatingId(null);
    }
  };

  return (
    <div className="page grid">
      <TaskForm
        onCreate={handleCreate}
        hint={
          limits?.max_tasks
            ? `Admins can create up to ${limits.max_tasks} tasks. New tasks start as 'To do'.`
            : "Admins can create tasks. New tasks start as 'To do'."
        }
      />

      <section className="card">
        <div className="card-header">
          <h2>All tasks ({tasks.length})</h2>
          <button type="button" className="secondary" onClick={() => void load()} disabled={loading}>
            Refresh
          </button>
        </div>

        {limits && (
          <div className="limits">
            <LimitCounter label="Tasks created" count={tasks.length} max={limits.max_tasks} />
            {assignee && (
              <LimitCounter
                label={`Assigned to ${assigneeName}`}
                count={assigneeTaskCount}
                max={limits.max_tasks_per_assignee}
              />
            )}
          </div>
        )}

        {loading && <StatusBanner kind="loading">Loading tasks…</StatusBanner>}
        {loadError && <StatusBanner kind="error">{loadError}</StatusBanner>}
        {!loading && !loadError && (
          <>
            <TaskList
              tasks={tasks}
              emptyMessage="No tasks yet. Create one with the form."
              selectedIds={selected}
              onToggleSelect={toggleSelect}
              onStatusChange={handleStatusChange}
              updatingId={updatingId}
            />

            <div className="assign-bar">
              <span>{selected.size} selected</span>
              <label className="inline">
                Assign to
                <select value={assignee} onChange={(e) => setAssignee(e.target.value)}>
                  {staff.length === 0 && <option value="">No staff users</option>}
                  {staff.map((u) => (
                    <option key={u.id} value={u.email}>
                      {u.full_name} ({u.email})
                    </option>
                  ))}
                </select>
              </label>
              <button
                type="button"
                onClick={handleAssign}
                disabled={assigning || selected.size === 0 || !assignee}
              >
                {assigning ? "Assigning…" : "Assign selected"}
              </button>
            </div>
          </>
        )}
        {feedback && <StatusBanner kind={feedback.kind}>{feedback.message}</StatusBanner>}
      </section>
    </div>
  );
}
