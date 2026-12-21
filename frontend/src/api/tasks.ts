import { apiRequest } from "./client";
import type {
  AssignTasksResponse,
  CreateTaskInput,
  MyTasksResponse,
  Task,
  TaskLimits,
  UpdateTaskInput,
} from "./types";

export function createTask(token: string, input: CreateTaskInput): Promise<Task> {
  return apiRequest<Task>("/tasks", { method: "POST", token, body: input });
}

export function listAllTasks(token: string): Promise<Task[]> {
  return apiRequest<Task[]>("/tasks", { token });
}

export function assignTasks(
  token: string,
  taskIds: string[],
  assigneeEmail: string,
): Promise<AssignTasksResponse> {
  return apiRequest<AssignTasksResponse>("/tasks/assign", {
    method: "POST",
    token,
    body: { task_ids: taskIds, assignee_email: assigneeEmail },
  });
}

export function updateTask(token: string, id: string, input: UpdateTaskInput): Promise<Task> {
  return apiRequest<Task>(`/tasks/${encodeURIComponent(id)}`, {
    method: "PATCH",
    token,
    body: input,
  });
}

export function viewMyTasks(token: string): Promise<MyTasksResponse> {
  return apiRequest<MyTasksResponse>("/tasks/view-my-tasks", { token });
}

export function getTaskLimits(token: string): Promise<TaskLimits> {
  return apiRequest<TaskLimits>("/tasks/limits", { token });
}
