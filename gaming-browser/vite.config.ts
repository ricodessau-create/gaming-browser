import { spawn, spawnSync } from "node:child_process";
import { dirname, join } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";

const projectRoot = dirname(fileURLToPath(import.meta.url));

/**
 * Entwicklungsbrücke: baut den Rust-Host, startet ihn als Prozess und
 * übersetzt `POST /ipc` in eine JSON-Zeile auf seinem stdin.
 * Anfragen laufen strikt nacheinander, damit Antworten zuordenbar bleiben.
 */
function hostBridge(): Plugin {
  return {
    name: "andromeda-host-bridge",
    apply: "serve",
    configureServer(server) {
      const build = spawnSync("cargo", ["build", "--quiet", "-p", "browser-host"], {
        cwd: projectRoot,
        stdio: "inherit"
      });

      if (build.status !== 0) {
        throw new Error("Der Rust-Host konnte nicht gebaut werden (cargo build).");
      }

      const executable = join(
        projectRoot,
        "target",
        "debug",
        process.platform === "win32" ? "browser-host.exe" : "browser-host"
      );

      const host = spawn(executable, ["--session", join(projectRoot, ".andromeda", "session.json")], {
        cwd: projectRoot,
        stdio: ["pipe", "pipe", "inherit"]
      });

      const waiting: Array<{ resolve: (line: string) => void; reject: (error: Error) => void }> = [];

      createInterface({ input: host.stdout }).on("line", (line) => {
        waiting.shift()?.resolve(line);
      });

      host.on("exit", () => {
        for (const entry of waiting.splice(0)) {
          entry.reject(new Error("Der Rust-Host wurde beendet."));
        }
      });

      const stop = () => host.kill();
      server.httpServer?.on("close", stop);
      process.on("exit", stop);

      const ask = (line: string) =>
        new Promise<string>((resolve, reject) => {
          const timer = setTimeout(() => reject(new Error("Zeitüberschreitung beim Rust-Host.")), 10_000);

          waiting.push({
            resolve: (answer) => {
              clearTimeout(timer);
              resolve(answer);
            },
            reject
          });

          host.stdin.write(`${line}\n`);
        });

      let queue: Promise<unknown> = Promise.resolve();

      const allowedOrigin = "http://127.0.0.1:5173";

      server.middlewares.use("/ipc", (request, response) => {
        // Schutz vor fremden Webseiten (CSRF) und DNS-Rebinding: Der Host nimmt
        // nur Anfragen der eigenen Oberfläche an, sonst könnte jede Seite im
        // Browser des Entwicklers den Kern steuern.
        const origin = request.headers.origin;
        const fetchSite = request.headers["sec-fetch-site"];
        const contentType = request.headers["content-type"] ?? "";

        if (
          request.headers.host !== "127.0.0.1:5173" ||
          (origin !== undefined && origin !== allowedOrigin) ||
          (fetchSite !== undefined && fetchSite !== "same-origin") ||
          !contentType.startsWith("application/json")
        ) {
          response.statusCode = 403;
          response.end();
          return;
        }

        if (request.method !== "POST") {
          response.statusCode = 405;
          response.end();
          return;
        }

        const chunks: Buffer[] = [];
        let size = 0;

        request.on("data", (chunk: Buffer) => {
          size += chunk.length;
          if (size <= 64 * 1024) chunks.push(chunk);
        });

        request.on("end", () => {
          if (size > 64 * 1024) {
            response.statusCode = 413;
            response.end();
            return;
          }

          let line: string;
          try {
            line = JSON.stringify(JSON.parse(Buffer.concat(chunks).toString("utf8")));
          } catch {
            response.statusCode = 400;
            response.end();
            return;
          }

          const job = queue.then(() => ask(line));
          queue = job.catch(() => undefined);

          job
            .then((answer) => {
              response.setHeader("content-type", "application/json");
              response.end(answer);
            })
            .catch((failure: Error) => {
              response.statusCode = 502;
              response.end(failure.message);
            });
        });
      });
    }
  };
}

/** Content-Security-Policy für den Produktions-Build. */
function contentSecurityPolicy(): Plugin {
  const policy = [
    "default-src 'self'",
    "script-src 'self'",
    "style-src 'self' 'unsafe-inline'",
    "img-src 'self' data:",
    "connect-src 'self' ipc: http://ipc.localhost",
    "frame-src https:",
    "object-src 'none'",
    "base-uri 'none'",
    "form-action 'self'"
  ].join("; ");

  return {
    name: "andromeda-csp",
    apply: "build",
    transformIndexHtml() {
      return [
        {
          tag: "meta",
          attrs: { "http-equiv": "Content-Security-Policy", content: policy },
          injectTo: "head-prepend"
        }
      ];
    }
  };
}

export default defineConfig({
  plugins: [react(), hostBridge(), contentSecurityPolicy()],
  root: "apps/desktop",
  base: "./",
  server: {
    host: "127.0.0.1",
    port: 5173,
    strictPort: true
  },
  build: {
    outDir: "../../dist/desktop",
    emptyOutDir: true,
    sourcemap: false,
    target: "es2022"
  }
});
