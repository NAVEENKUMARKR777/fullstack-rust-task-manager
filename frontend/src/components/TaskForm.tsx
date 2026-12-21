import { useState, type FormEvent } from "react";
import { ApiError, errorMessage } from "../api/client";
import type { CreateTaskInput, Task, TaskPriority } from "../api/types";
import { StatusBanner } from "./StatusBanner";

interface TaskFormProps {
  onCreate: (input: CreateTaskInput) => Promise<Task>;
  title?: string;
  hint?: string;
}

type Feedback = { kind: "success" | "error"; message: string } | null;

function describeCreateError(error: unknown): string {
  if (error instanceof ApiError && error.isForbidden) {
    return `403 Forbidden: your account is not allowed to create tasks. Only admins can create tasks. (Server said: "${error.message}")`;
  }
  return errorMessage(error);
}

export function TaskForm({ onCreate, title = "Create a task", hint }: TaskFormProps) {
  const [taskTitle, setTaskTitle] = useState("");
  const [description, setDescription] = useState("");
  const [priority, setPriority] = useState<TaskPriority>("medium");
  const [submitting, setSubmitting] = useState(false);
  const [feedback, setFeedback] = useState<Feedback>(null);

  const handleSubmit = async (event: FormEvent) => {
    event.preventDefault();
    setSubmitting(true);
    setFeedback(null);
    try {
      const task = await onCreate({
        title: taskTitle,
        description: description || undefined,
        priority,
      });
      setFeedback({ kind: "success", message: `Created "${task.title}".` });
      setTaskTitle("");
      setDescription("");
    } catch (error) {
      setFeedback({ kind: "error", message: describeCreateError(error) });
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <form className="card" onSubmit={handleSubmit}>
      <h2>{title}</h2>
      {hint && <p className="muted">{hint}</p>}
      <label>
        Title
        <input
          value={taskTitle}
          onChange={(e) => setTaskTitle(e.target.value)}
          maxLength={200}
          required
        />
      </label>
      <label>
        Description
        <textarea
          rows={2}
          value={description}
          onChange={(e) => setDescription(e.target.value)}
          maxLength={2000}
        />
      </label>
      <label>
        Priority
        <select value={priority} onChange={(e) => setPriority(e.target.value as TaskPriority)}>
          <option value="high">High</option>
          <option value="medium">Medium</option>
          <option value="low">Low</option>
        </select>
      </label>

      {feedback && <StatusBanner kind={feedback.kind}>{feedback.message}</StatusBanner>}

      <button type="submit" disabled={submitting}>
        {submitting ? "Creating…" : "Create task"}
      </button>
    </form>
  );
}
