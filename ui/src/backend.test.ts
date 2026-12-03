import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { send } from "./backend";
import { view } from "./testing";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

test("actions go to the dispatch command", async () => {
  vi.mocked(invoke).mockResolvedValue(view());
  await expect(send({ type: "nudge", delta: 5 })).resolves.toEqual(view());
  expect(invoke).toHaveBeenCalledWith("dispatch", {
    action: { type: "nudge", delta: 5 },
  });
});
