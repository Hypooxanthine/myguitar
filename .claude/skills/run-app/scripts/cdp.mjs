// Reads and drives the app's page through the WebView's DevTools protocol.
//   node cdp.mjs eval "<JS expression>"   prints its value as JSON; promises are awaited
//   node cdp.mjs eval -                   the same, the expression read from stdin
//   node cdp.mjs snap                     an outline of what the user sees: tool,
//                                         headings, controls and their state, dialogs
//   node cdp.mjs wait "<JS expression>" [ms]   until it is truthy (default 5000 ms)
//   node cdp.mjs locate "<query>"         the centre of an element, in CSS pixels
//                                         of the page, for input.ps1 -At
//   node cdp.mjs errors                   uncaught errors and console.error since
//                                         the page loaded (or the first cdp.mjs call)
//   node cdp.mjs shot <file.png>          saves a screenshot of the page
//
// A query is a CSS selector, or `text=Name` for the visible element whose
// accessible name (aria-label, else its text) is Name. `text=` prefers
// buttons, options, links and inputs, then any element; `text=Name@2` takes
// the second match.
import { readFileSync, writeFileSync } from "node:fs";

const [mode, arg, extra] = process.argv.slice(2);
const MODES = ["eval", "snap", "wait", "locate", "errors", "shot"];
if (!MODES.includes(mode) || (!arg && !["snap", "errors"].includes(mode))) {
  console.error(
    "usage: node cdp.mjs eval <expr>|- | snap | wait <expr> [ms] | locate <query> | errors | shot <file.png>",
  );
  process.exit(2);
}

let targets;
try {
  targets = await (await fetch("http://127.0.0.1:9222/json")).json();
} catch {
  console.error("No app on CDP port 9222: run start.ps1 first.");
  process.exit(4);
}
const page = targets.find((target) => target.type === "page");
const socket = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((resolve) => socket.addEventListener("open", resolve));

let last = 0;
function call(method, params = {}) {
  const id = ++last;
  socket.send(JSON.stringify({ id, method, params }));
  return new Promise((resolve, reject) => {
    const listen = (event) => {
      const message = JSON.parse(event.data);
      if (message.id !== id) return;
      socket.removeEventListener("message", listen);
      if (message.error) reject(new Error(message.error.message));
      else resolve(message.result);
    };
    socket.addEventListener("message", listen);
  });
}

async function evaluate(expression) {
  const { result, exceptionDetails } = await call("Runtime.evaluate", {
    expression,
    awaitPromise: true,
    returnByValue: true,
  });
  if (exceptionDetails) {
    throw new Error(
      exceptionDetails.exception?.description ?? exceptionDetails.text,
    );
  }
  return result.value;
}

// Helpers installed in the page under window.__run: the error log and the
// queries. Installed at every call, as a reload wipes them.
const HELPERS = String.raw`(() => {
  // The log and its listeners once per page; the queries afresh, so that
  // an edited cdp.mjs takes effect.
  const log = window.__run?.log ?? [];
  if (!window.__run) {
    const push = (kind, text) => log.push({ kind, text: String(text), at: Date.now() });
    addEventListener("error", (e) => push("error", e.error?.stack ?? e.message));
    addEventListener("unhandledrejection", (e) => push("rejection", e.reason?.stack ?? e.reason));
    const error = console.error.bind(console);
    console.error = (...args) => { push("console", args.join(" ")); error(...args); };
  }
  const shown = (el) => {
    const box = el.getBoundingClientRect();
    return box.width > 0 && box.height > 0 && getComputedStyle(el).visibility !== "hidden";
  };
  // Its text as a screen reader hears it: aria-hidden parts left out.
  const heard = (el) => {
    if (!el) return null;
    let text = "";
    const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    while (walker.nextNode()) {
      const parent = walker.currentNode.parentElement;
      // A label holds its control: its options are not part of the name.
      if (!parent.closest("[aria-hidden=true]") && (el.tagName === "SELECT" || !parent.closest("select"))) text += walker.currentNode.data + " ";
    }
    return text;
  };
  const name = (el) => (el.getAttribute("aria-label") ??
    (el.getAttribute("aria-labelledby") && heard(document.getElementById(el.getAttribute("aria-labelledby")))) ??
    (el.labels?.[0] ? heard(el.labels[0]) : null) ?? heard(el) ?? "").replace(/\s+/g, " ").trim();
  const INTERACTIVE = "button, [role=option], [role=menuitem], a, input, select, [role=region], [role=listbox]";
  function find(query) {
    if (!query.startsWith("text=")) return [...document.querySelectorAll(query)].filter(shown);
    let wanted = query.slice(5), nth = 1;
    const at = wanted.match(/@(\d+)$/);
    if (at) { nth = +at[1]; wanted = wanted.slice(0, at.index); }
    const match = (els) => [...els].filter((el) => shown(el) && name(el) === wanted);
    let found = match(document.querySelectorAll(INTERACTIVE));
    if (found.length === 0) found = match(document.querySelectorAll("body *"));
    return found.slice(nth - 1);
  }
  function locate(query) {
    const el = find(query)[0];
    if (!el) throw new Error("Nothing visible matches " + query);
    el.scrollIntoView({ block: "nearest", inline: "nearest" });
    const box = el.getBoundingClientRect();
    return { x: Math.round(box.left + box.width / 2), y: Math.round(box.top + box.height / 2),
      dpr: devicePixelRatio, tag: el.tagName.toLowerCase(), name: name(el).slice(0, 60) };
  }
  // One line per thing the user can see or use, with its state.
  function snap() {
    const out = [];
    const tool = document.querySelector("section[aria-label]")?.getAttribute("aria-label") ?? "none";
    out.push("tool: " + tool + "   focus: " + describe(document.activeElement) +
      "   fullscreen-ish: " + (innerWidth === screen.width && innerHeight === screen.height));
    for (const el of document.querySelectorAll("h1, h2, h3, [role=alert], [role=status], [role=dialog], [role=menu], button, input, select, [role=option], [role=region]")) {
      if (!shown(el)) continue;
      if (el.closest("[role=listbox]") && el.tagName === "BUTTON") continue;
      const line = describe(el);
      if (line) out.push(line);
    }
    return out.join("\n");
  }
  function describe(el) {
    if (!el || el === document.body) return "body";
    const role = el.getAttribute("role") ?? el.tagName.toLowerCase();
    const n = name(el).slice(0, 80);
    const s = [];
    for (const a of ["aria-pressed", "aria-selected", "aria-current", "aria-expanded", "aria-disabled"]) {
      const v = el.getAttribute(a);
      if (v !== null && v !== "false") s.push(a.slice(5) + (v === "true" ? "" : "=" + v));
    }
    if (el.disabled) s.push("disabled");
    if (el === document.activeElement) s.push("focused");
    if (el.tagName === "INPUT" && (el.type === "checkbox" || el.type === "radio")) s.push(el.checked ? "checked" : "unchecked");
    else if ("value" in el && el.tagName !== "BUTTON" && el.tagName !== "LI") s.push("value=" + JSON.stringify(el.value));
    if (role === "region" && el.scrollHeight > el.clientHeight) s.push("scrollTop=" + Math.round(el.scrollTop) + "/" + (el.scrollHeight - el.clientHeight));
    if (role === "region" && el.scrollWidth > el.clientWidth) s.push("scrollLeft=" + Math.round(el.scrollLeft) + "/" + (el.scrollWidth - el.clientWidth));
    const depth = el.closest("[role=dialog]") ? "  [dialog] " : el.closest("[role=menu]") ? "  [menu] " : "";
    return depth + role + (n ? " \"" + n + "\"" : "") + (s.length ? " (" + s.join(", ") + ")" : "");
  }
  window.__run = { log, find, locate, snap, name };
})()`;

try {
  await evaluate(HELPERS);
  if (mode === "eval") {
    const expression = arg === "-" ? readFileSync(0, "utf8") : arg;
    console.log(JSON.stringify(await evaluate(expression)));
  } else if (mode === "snap") {
    console.log(await evaluate("window.__run.snap()"));
  } else if (mode === "wait") {
    const deadline = Date.now() + Number(extra ?? 5000);
    let value;
    for (;;) {
      try {
        value = await evaluate(arg);
      } catch {
        value = undefined;
      }
      if (value) break;
      if (Date.now() > deadline) throw new Error(`Still false after ${extra ?? 5000} ms: ${arg}`);
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
    console.log(JSON.stringify(value));
  } else if (mode === "locate") {
    console.log(JSON.stringify(await evaluate(`window.__run.locate(${JSON.stringify(arg)})`)));
  } else if (mode === "errors") {
    const log = await evaluate("window.__run.log");
    console.log(log.length ? log.map((e) => `${e.kind}: ${e.text}`).join("\n") : "none");
  } else {
    const { data } = await call("Page.captureScreenshot", { format: "png" });
    writeFileSync(arg, Buffer.from(data, "base64"));
    console.log("saved", arg);
  }
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
socket.close();
