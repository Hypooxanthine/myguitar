import * as matchers from "@testing-library/jest-dom/matchers";
import { cleanup } from "@testing-library/svelte";
import { afterEach, expect } from "vitest";

expect.extend(matchers);

// Unmounts each test's components: vitest globals are off.
afterEach(() => cleanup());
