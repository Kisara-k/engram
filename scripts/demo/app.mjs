// Runs the development build for the demo: on a made-up second brain, with a profile, shared folder
// and scripted model of its own, all removed afterwards. The owner's Engram may stay open.
import { execFile, spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, openSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { BREAKS, HABITS, startModel } from "./model.mjs";
import { writeNotes } from "./notes.mjs";

const run = promisify(execFile);
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const root = fileURLToPath(new URL("../..", import.meta.url));
const VAULT = join(root, "tmp/demo-vault");
const IDENTIFIER = "studio.engram.desktop.demo.dev";
const PROFILE = [process.env.APPDATA, process.env.LOCALAPPDATA].map((dir) => join(dir, IDENTIFIER));

export const PORT = 9224;
const pages = () => fetch(`http://127.0.0.1:${PORT}/json`).then((r) => r.json(), () => null);

/** Runs `body` in the app's window, with `invoke` for its commands, through scripts/devtools.mjs. */
async function inApp(scratch, body) {
  const file = join(scratch, "step.js");
  writeFileSync(file, body);
  const { stdout } = await run(process.execPath, [join(root, "scripts/devtools.mjs"), "run", "main", file], {
    env: { ...process.env, DEVTOOLS_PORT: String(PORT) },
  });
  return JSON.parse(stdout.trim() === "undefined" ? "null" : stdout);
}

/** What has happened before the first picture: a source added, one waiting, a note whose text was lost. */
const BEFORE = `
  const wait = (ms) => new Promise((done) => setTimeout(done, ms));
  const instruction = "Extract the key insights with relevant examples and action steps, and add them to my second brain.";
  const add = async ({ title, text }) => {
    const file = await invoke("attach_text", { title, text });
    const { id } = await invoke("request_submit", { text: instruction, files: [file], options: {} });
    for (let i = 0; i < 100; i++) {
      const now = await invoke("request_get", { id });
      if (now.state === "needs_review") return id;
      if (now.state === "failed") throw new Error(now.error.message);
      await wait(200);
    }
    throw new Error("The source was not read in time.");
  };
  const edit = async (path, change) => {
    const doc = await invoke("note_read", { path });
    await invoke("note_save", { path, content: change(doc.content), baseHash: doc.hash });
  };
  const id = await add(${JSON.stringify(HABITS)});
  await invoke("review_update", { id, patch: { tick_all: true } });
  await invoke("review_apply", { id });
  await add(${JSON.stringify(BREAKS)});
  await invoke("journal_add", { text: "Read twenty pages before breakfast. See [[Tie a new habit to an old one]]." });
  await invoke("note_rename", { from: "Notes/Balcony plan.md", to: "Notes/Balcony garden.md" });
  await edit("Notes/Exam plan.md", (t) => t.slice(0, t.indexOf("- [ ]")) + "- [ ] Read the whole book again\\n");
  return true;
`;

export async function startApp() {
  const scratch = mkdtempSync(join(tmpdir(), "engram-demo-"));
  if (await pages()) {
    // Another run of this script may be keeping the app open. Any other app here is not ours to use.
    const open = await inApp(scratch, `return (await invoke("app_start")).brain?.root ?? "";`).catch(() => "");
    rmSync(scratch, { recursive: true, force: true });
    if (relative(open, VAULT) === "") return { stop: async () => {} };
    throw new Error(`Port ${PORT} is in use: close the development build that runs with remote debugging.`);
  }
  const model = await startModel();
  let child;

  const stop = async () => {
    model.stop();
    if (child && child.exitCode === null) {
      await inApp(scratch, `setTimeout(() => invoke("plugin:window|close", { label: "main" }), 50); return true;`).catch(() => {});
      for (let i = 0; i < 40 && child.exitCode === null; i++) await sleep(250);
      // Only what was started here: the process and its children.
      if (child.exitCode === null) await run("taskkill", ["/PID", String(child.pid), "/T", "/F"]).catch(() => {});
    }
    for (const dir of [...PROFILE, scratch]) rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  };

  try {
    for (const dir of PROFILE) rmSync(dir, { recursive: true, force: true });
    const shared = join(scratch, "shared");
    mkdirSync(join(shared, "models"), { recursive: true });
    const preset = (id, name) => ({ id, name, builtin: true, provider: "ollama", model: "sample-model", reasoning: null });
    writeFileSync(
      join(shared, "models/models.json"),
      JSON.stringify({
        version: 1,
        providers: { ollama: { base_url: model.url } },
        presets: [preset("quick", "Quick"), preset("standard", "Standard"), preset("deep", "Deep")],
        tasks: {},
      }),
    );

    const config = JSON.parse(readFileSync(join(root, "src-tauri/tauri.conf.json"), "utf8"));
    // Never shown: it draws all the same, and takes neither the screen nor the keyboard.
    const window = { ...config.app.windows[0], width: 1280, height: 800, focus: false, visible: false };
    const demoConfig = join(scratch, "demo.conf.json");
    writeFileSync(demoConfig, JSON.stringify({ productName: "Engram Demo", identifier: IDENTIFIER, app: { windows: [window] } }));

    const log = join(scratch, "app.log");
    const out = openSync(log, "w");
    child = spawn(process.execPath, [join(root, "node_modules/@tauri-apps/cli/tauri.js"), "dev", "--no-watch", "--config", demoConfig], {
      cwd: root,
      windowsHide: true,
      stdio: ["ignore", out, out],
      env: {
        ...process.env,
        ENGRAM_LOCATION: writeNotes(VAULT),
        AGENTIC_SHARED_DIR: shared,
        // A covered window keeps drawing.
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT} --disable-features=CalculateNativeWinOcclusion,msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-backgrounding-occluded-windows --disable-renderer-backgrounding`,
      },
    });
    console.log("Starting the development build (a first build takes some minutes)");
    const until = Date.now() + 15 * 60_000;
    while (!(await pages())?.some((p) => p.url.includes("localhost:1430"))) {
      if (child.exitCode !== null || Date.now() > until) throw new Error(`The app did not start.\n${readFileSync(log, "utf8").slice(-3000)}`);
      await sleep(500);
    }
    for (let i = 0; ; i++) {
      const ready = await inApp(scratch, `return (await invoke("app_start")).brain?.root ?? null;`).catch(() => null);
      if (ready) break;
      if (i > 60) throw new Error("The app did not open the made-up second brain.");
      await sleep(500);
    }
    await inApp(scratch, BEFORE);
    model.pace.ms = 900;
    return { stop };
  } catch (e) {
    await stop();
    throw e;
  }
}
