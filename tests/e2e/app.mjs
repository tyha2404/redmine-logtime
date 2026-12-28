import { spawn } from "node:child_process";
import { createServer } from "node:net";
import { after } from "node:test";
import { fileURLToPath } from "node:url";

// Colour codes in its messages would break the JUnit report scripts/tdd reads.
process.env.FORCE_COLOR = "0";
const { chromium } = await import("playwright-core");

const root = fileURLToPath(new URL("../..", import.meta.url));

const freePort = () =>
  new Promise((resolve, reject) => {
    const s = createServer();
    s.once("error", reject);
    s.listen(0, "127.0.0.1", () => {
      const { port } = s.address();
      s.close(() => resolve(port));
    });
  });

/** Vite with the sample data (no Redmine), on a port of its own. */
async function serve() {
  const port = await freePort();
  const vite = spawn(
    process.execPath,
    ["node_modules/vite/bin/vite.js", "--host", "127.0.0.1", "--port", String(port), "--strictPort"],
    { cwd: root, env: { ...process.env, VITE_MOCK: "1" }, stdio: ["ignore", "ignore", "pipe"] },
  );
  let log = "";
  vite.stderr.on("data", (d) => (log += d));
  const url = `http://127.0.0.1:${port}/`;
  for (let i = 0; i < 100; i++) {
    if (vite.exitCode !== null) throw new Error(`Vite stopped: ${log}`);
    if (await fetch(url).then((r) => r.ok, () => false)) return { url, stop: () => vite.kill() };
    await new Promise((r) => setTimeout(r, 100));
  }
  vite.kill();
  throw new Error(`Vite did not answer: ${log}`);
}

let running;
const start = () =>
  (running ??= (async () => {
    const browser = await chromium.launch({ channel: "chrome" }).catch((e) => {
      throw new Error(`These tests need Google Chrome installed. ${e.message}`);
    });
    try {
      return { browser, server: await serve() };
    } catch (e) {
      await browser.close();
      throw e;
    }
  })());

after(async () => {
  const app = await running?.catch(() => null);
  await app?.browser.close();
  app?.server.stop();
});

/** The app on a page of its own, e.g. `open("page=calendar")`. */
export async function open(query) {
  const { browser, server } = await start();
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, locale: "vi-VN" });
  page.setDefaultTimeout(8000);
  await page.goto(`${server.url}?${query}`);
  return page;
}
