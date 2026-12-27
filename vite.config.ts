import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  // Tauri bu adresi bekler; doluysa başka porta kaymak yerine hata versin.
  server: { port: 1420, strictPort: true },
  // Mac'te Safari 15, Windows'ta güncel Edge motoru.
  build: { target: ["safari15", "edge120"] },
  test: { environment: "jsdom" },
});
