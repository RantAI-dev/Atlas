import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";

const example: Plugin = {
  name: "example",
  transformIndexHtml: {
    order: "pre",
    handler: (html) => html.replace("/src/app/main.tsx", "/src/example/main.tsx"),
  },
};

// `--mode example` starts the example in place of the console, in no build that is shipped.
export default defineConfig(({ mode }) => {
  const isExample = mode === "example";
  const target = process.env.API_URL ?? "http://127.0.0.1:8080";
  // The example has no sign-in, so its key is added here, where the browser cannot see it.
  const headers = isExample ? { authorization: `Bearer ${process.env.API_KEY}` } : {};
  const proxy = { "/v1": { target, headers } };
  return {
    plugins: [react(), tailwindcss(), ...(isExample ? [example] : [])],
    build: { outDir: isExample ? "dist-example" : "dist" },
    server: { proxy },
    preview: { proxy },
  };
});
