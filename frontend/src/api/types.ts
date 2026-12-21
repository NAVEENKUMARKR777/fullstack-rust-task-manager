// Mirrors the Rust API's JSON contract (backend/src/dto.rs).

export type Role = "admin" | "staff";
export type TaskStatus = "todo" | "in_progress" | "done";
export type TaskPriority = "low" | "medium" | "high";

export interface User {
  id: string;
  full_name: string;
  email: string;
  role: Role;
  created_at: string;
}

export interface Task {
  id: string;
  title: string;
  status: TaskStatus;
  priority: TaskPriority;
  assigned_to: string | null;
  description: string | null;
  created_by_id: string;
  created_at: string;
  updated_at: string;
}

export interface LoginResponse {
  login_challenge_id: string;
  expires_at: string;
  message: string;
}

export interface TokenResponse {
  access_token: string;
  token_type: "Bearer";
  expires_in: number;
  user: User;
}

export interface MyTasksResponse {
  user: { email: string; full_name: string; role: Role };
  tasks: Task[];
  summary: { total_assigned_tasks: number };
  cache: { hit: boolean };
}

export interface AssignTasksResponse {
  message: string;
  assigned_to: string;
  tasks: Task[];
}

/** `null` means unlimited. */
export interface TaskLimits {
  max_tasks: number | null;
  max_tasks_per_assignee: number | null;
}

export interface CreateTaskInput {
  title: string;
  description?: string;
  priority: TaskPriority;
}

export interface UpdateTaskInput {
  title?: string;
  description?: string;
  status?: TaskStatus;
  priority?: TaskPriority;
}

export interface EmailLog {
  id: string;
  to_email: string;
  subject: string;
  body: string;
  verification_code: string | null;
  created_at: string;
}

export interface SeedResponse {
  message: string;
  users: User[];
}
