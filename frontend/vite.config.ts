import { defineConfig, loadEnv } from "vite";
import react from "@vitejs/plugin-react";

// In development the app calls /api/* and Vite forwards it to the Rust API,
// mirroring what nginx does in the docker image. No CORS setup needed.
export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, process.cwd(), "");
  const target = env.VITE_API_PROXY_TARGET || "http://localhost:8080";

  return {
    plugins: [react()],
    server: {
      port: 5173,
      proxy: {
        "/api": {
          target,
          changeOrigin: true,
          rewrite: (path) => path.replace(/^\/api/, ""),
        },
      },
    },
  };
});
