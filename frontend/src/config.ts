/**
 * Show the dev mailbox and seed/reset shortcuts. They call development-only
 * API endpoints; set VITE_SHOW_DEV_TOOLS=false at build time to hide them.
 */
export const SHOW_DEV_TOOLS = import.meta.env.VITE_SHOW_DEV_TOOLS !== "false";
