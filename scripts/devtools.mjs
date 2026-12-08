// Inspect and drive the running development build through WebView2's DevTools protocol.
//
// Start the app with remote debugging enabled:
//   $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=9224"; pnpm app:dev
//
// Then:
//   node scripts/devtools.mjs list
//   node scripts/devtools.mjs shot <window> <file.png>
//   node scripts/devtools.mjs eval <window> "<javascript expression, may await>"
//   node scripts/devtools.mjs run <window> <file.js> [arg]
//   node scripts/devtools.mjs click|type|key|text <window> ...
//
// <window> is matched against the window label (main), read from the page.
const PORT = process.env.DEVTOOLS_PORT ?? "9224";
const base = `http://127.0.0.1:${PORT}`;

async function targets() {
  const res = await fetch(`${base}/json`);
  return (await res.json()).filter((t) => t.type === "page");
}

function connect(target) {
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  let id = 0;
  const pending = new Map();
  ws.addEventListener("message", (event) => {
    const msg = JSON.parse(event.data);
    if (msg.id && pending.has(msg.id)) {
      const { resolve, reject } = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) reject(new Error(msg.error.message));
      else resolve(msg.result);
    }
  });
  const ready = new Promise((resolve, reject) => {
    ws.addEventListener("open", resolve);
    ws.addEventListener("error", () => reject(new Error("cannot connect to the window")));
  });
  return {
    async send(method, params = {}) {
      await ready;
      return new Promise((resolve, reject) => {
        pending.set(++id, { resolve, reject });
        ws.send(JSON.stringify({ id, method, params }));
      });
    },
    close: () => ws.close(),
  };
}

async function evaluate(client, expression) {
  const result = await client.send("Runtime.evaluate", {
    expression: `(async () => (${expression}))()`,
    awaitPromise: true,
    returnByValue: true,
  });
  if (result.exceptionDetails) {
    throw new Error(result.exceptionDetails.exception?.description ?? result.exceptionDetails.text);
  }
  return result.result.value;
}

async function find(label) {
  for (const target of await targets()) {
    const client = connect(target);
    try {
      const found = await evaluate(client, "window.__TAURI_INTERNALS__?.metadata?.currentWindow?.label");
      if (found === label) return client;
    } catch {
      // not a Tauri page
    }
    client.close();
  }
  throw new Error(`no window with label "${label}"`);
}

const [command, ...args] = process.argv.slice(2);
try {
  if (command === "list") {
    for (const target of await targets()) {
      const client = connect(target);
      const label = await evaluate(client, "window.__TAURI_INTERNALS__?.metadata?.currentWindow?.label").catch(() => "?");
      console.log(`${label}\t${target.url}`);
      client.close();
    }
  } else if (command === "shot") {
    const client = await find(args[0]);
    const { data } = await client.send("Page.captureScreenshot", { format: "png" });
    const { writeFileSync } = await import("node:fs");
    writeFileSync(args[1], Buffer.from(data, "base64"));
    console.log(args[1]);
    client.close();
  } else if (command === "eval") {
    const client = await find(args[0]);
    console.log(JSON.stringify(await evaluate(client, args[1]), null, 2));
    client.close();
  } else if (command === "run") {
    // Runs a script file as the body of an async function in the page; `invoke` calls a command.
    const client = await find(args[0]);
    const { readFileSync } = await import("node:fs");
    const body = readFileSync(args[1], "utf8");
    const expression = `(async () => { const invoke = window.__TAURI_INTERNALS__.invoke; const arg = ${JSON.stringify(args[2] ?? null)};\n${body}\n})()`;
    console.log(JSON.stringify(await evaluate(client, expression), null, 2));
    client.close();
  } else if (command === "click") {
    // Clicks with real mouse events what a user would aim at: a control found by its
    // accessible name or visible text (the last match that is visible, so a dialog or menu
    // on top wins), or by a CSS selector when the argument starts with "css:".
    const client = await find(args[0]);
    const point = await evaluate(
      client,
      `(() => {
        const want = ${JSON.stringify(args[1])};
        const visible = (el) => { const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0 && getComputedStyle(el).visibility !== "hidden"; };
        let found;
        if (want.startsWith("css:")) found = [...document.querySelectorAll(want.slice(4))].filter(visible);
        else {
          const name = (el) => (el.getAttribute("aria-label") ?? el.innerText ?? "").trim();
          const all = [...document.querySelectorAll("button, a, [role=menuitem], [role=menuitemradio], [role=switch], [role=radio], input, textarea, summary")].filter(visible);
          found = all.filter((el) => name(el) === want);
          if (!found.length) found = all.filter((el) => name(el).startsWith(want) || el.getAttribute("placeholder") === want);
        }
        const el = found[found.length - 1];
        if (!el) return null;
        el.scrollIntoView({ block: "nearest" });
        const r = el.getBoundingClientRect();
        const x = r.left + r.width / 2, y = r.top + r.height / 2;
        const top = document.elementFromPoint(x, y);
        return { x, y, covered: !(top === el || el.contains(top) || top?.contains(el)), disabled: !!el.disabled };
      })()`,
    );
    if (!point) throw new Error(`nothing to click named "${args[1]}"`);
    if (point.disabled) throw new Error(`"${args[1]}" is disabled`);
    if (point.covered) throw new Error(`"${args[1]}" is covered by something else`);
    for (const type of ["mouseMoved", "mousePressed", "mouseReleased"]) {
      await client.send("Input.dispatchMouseEvent", { type, x: point.x, y: point.y, button: "left", clickCount: 1 });
    }
    console.log(`clicked ${args[1]}`);
    client.close();
  } else if (command === "type") {
    // Types into whatever has the focus, as the keyboard would.
    const client = await find(args[0]);
    await client.send("Input.insertText", { text: args[1] });
    console.log("typed");
    client.close();
  } else if (command === "key") {
    const client = await find(args[0]);
    const codes = { Enter: 13, Escape: 27, Tab: 9, ArrowDown: 40, ArrowUp: 38 };
    const key = args[1];
    const params = { key, code: key, windowsVirtualKeyCode: codes[key] ?? 0, text: key === "Enter" ? "\r" : undefined };
    await client.send("Input.dispatchKeyEvent", { type: "keyDown", ...params });
    await client.send("Input.dispatchKeyEvent", { type: "keyUp", ...params });
    console.log(`pressed ${key}`);
    client.close();
  } else if (command === "text") {
    // The visible text of the window, for checking what a user would read.
    const client = await find(args[0]);
    console.log(await evaluate(client, `(document.querySelector(${JSON.stringify(args[1] ?? "body")})?.innerText ?? "")`));
    client.close();
  } else {
    console.error(
      "usage: devtools.mjs list | shot <window> <file> | eval <window> <js> | run <window> <file.js> [arg]\n" +
        "       | click <window> <name or css:selector> | type <window> <text> | key <window> <Key> | text <window> [selector]",
    );
    process.exit(2);
  }
} catch (e) {
  console.error(String(e.message ?? e));
  process.exit(1);
}
