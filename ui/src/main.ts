// Starts the UI. Mounting only: excluded from coverage.
import { mount } from "svelte";
import App from "./App.svelte";
import { send } from "./backend";
import { trackFocusRing } from "./focus-ring";
import { platform } from "./platform";
import "./app.css";

trackFocusRing(document);

const target = document.getElementById("app");
if (!target) throw new Error("missing #app element");
mount(App, { target, props: { send, platform } });
