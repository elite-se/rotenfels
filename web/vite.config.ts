import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  // Relative, so that the app runs from any path, such as GitHub Pages'
  // /rotenfels/.
  base: "./",
  plugins: [react()],
  test: { passWithNoTests: true },
});
