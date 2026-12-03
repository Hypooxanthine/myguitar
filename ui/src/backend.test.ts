import { Channel, invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { send, type Progress } from "./backend";
import { view } from "./testing";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  Channel: class {
    onmessage: (message: unknown) => void = () => {};
  },
}));

test("actions go to the dispatch command, with a progress channel", async () => {
  vi.mocked(invoke).mockResolvedValue(view());
  await expect(send({ type: "nudge", delta: 5 })).resolves.toEqual(view());
  expect(invoke).toHaveBeenCalledWith("dispatch", {
    action: { type: "nudge", delta: 5 },
    progress: expect.any(Channel),
  });
});

test("progress sent by the backend reaches the caller", async () => {
  vi.mocked(invoke).mockResolvedValue(view());
  const seen: Progress[] = [];
  await send({ type: "confirmImport" }, (progress) => seen.push(progress));
  const [, args] = vi.mocked(invoke).mock.lastCall!;
  const channel = (args as { progress: Channel<Progress> }).progress;
  channel.onmessage({ type: "importing", done: 1, total: 2 });
  expect(seen).toEqual([{ type: "importing", done: 1, total: 2 }]);
});
