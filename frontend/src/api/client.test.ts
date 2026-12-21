import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError, apiRequest } from "./client";

function mockFetch(status: number, body: unknown) {
  const fn = vi.fn().mockResolvedValue(
    new Response(body === undefined ? "" : JSON.stringify(body), { status }),
  );
  vi.stubGlobal("fetch", fn);
  return fn;
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("apiRequest", () => {
  it("attaches the JWT as a Bearer token", async () => {
    const fetchMock = mockFetch(200, { ok: true });
    await apiRequest("/tasks/view-my-tasks", { token: "abc.def.ghi" });

    const [url, init] = fetchMock.mock.calls[0];
    expect(url).toBe("/api/tasks/view-my-tasks");
    expect(init.headers.Authorization).toBe("Bearer abc.def.ghi");
  });

  it("sends no Authorization header without a token", async () => {
    const fetchMock = mockFetch(200, {});
    await apiRequest("/auth/login", { method: "POST", body: { email: "a" } });

    const [, init] = fetchMock.mock.calls[0];
    expect(init.headers.Authorization).toBeUndefined();
    expect(init.headers["Content-Type"]).toBe("application/json");
    expect(init.body).toBe(JSON.stringify({ email: "a" }));
  });

  it("returns the parsed JSON body", async () => {
    mockFetch(200, { cache: { hit: true } });
    await expect(apiRequest("/x")).resolves.toEqual({ cache: { hit: true } });
  });

  it("maps a 403 response to a forbidden ApiError with the server message", async () => {
    mockFetch(403, {
      error: { code: "forbidden", message: "Only admin users can perform this action" },
    });

    const error = await apiRequest("/tasks", { method: "POST", token: "t", body: {} }).catch(
      (e: unknown) => e,
    );
    expect(error).toBeInstanceOf(ApiError);
    expect((error as ApiError).isForbidden).toBe(true);
    expect((error as ApiError).code).toBe("forbidden");
    expect((error as ApiError).message).toBe("Only admin users can perform this action");
  });

  it("reports network failures clearly", async () => {
    vi.stubGlobal("fetch", vi.fn().mockRejectedValue(new TypeError("fetch failed")));
    const error = await apiRequest("/x").catch((e: unknown) => e);
    expect(error).toBeInstanceOf(ApiError);
    expect((error as ApiError).status).toBe(0);
  });
});
