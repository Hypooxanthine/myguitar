// Reads and drives the app's page through the WebView's DevTools protocol.
//   node cdp.mjs eval "<JS expression>"   prints its value as JSON; promises are awaited
//   node cdp.mjs shot <file.png>          saves a screenshot of the page
import { writeFileSync } from "node:fs";

const [mode, arg] = process.argv.slice(2);
if (!["eval", "shot"].includes(mode) || !arg) {
  console.error('usage: node cdp.mjs eval "<expression>" | shot <file.png>');
  process.exit(2);
}
const targets = await (await fetch("http://127.0.0.1:9222/json")).json();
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

if (mode === "eval") {
  const { result, exceptionDetails } = await call("Runtime.evaluate", {
    expression: arg,
    awaitPromise: true,
    returnByValue: true,
  });
  if (exceptionDetails) {
    console.error(exceptionDetails.exception?.description ?? exceptionDetails.text);
    process.exitCode = 1;
  } else {
    console.log(JSON.stringify(result.value));
  }
} else {
  const { data } = await call("Page.captureScreenshot", { format: "png" });
  writeFileSync(arg, Buffer.from(data, "base64"));
  console.log("saved", arg);
}
socket.close();
