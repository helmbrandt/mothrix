// SPDX-License-Identifier: MPL-2.0
//
// Where a message can be forwarded is Rust's to list (the open room's
// account's rooms first, as in the terminal): the page shows its answer
// for what is typed, in its order, and nothing it did not answer for.

import { expect, open, test } from "nsh/test";
import snapshot from "../ios/MothrixTests/Fixtures/snapshot.json";
import { apply, type Room } from "./src/bridge";
import { forwardList } from "./src/Pages";

const room = (id: string) => ({ id, name: id }) as Room;
const ids = (list: Room[]) => list.map((room) => room.id);

test("the rooms to forward to are Rust's, in its order, for what was typed last", () => {
  apply({ type: "rooms", rooms: [room("!a"), room("work/!b"), room("!c")] });
  apply({ type: "ask", kind: "forward_targets", asked: 1, by: "" });
  expect(forwardList()).toEqual([]);
  // The open room's account (work) first: not the room list's order.
  apply({ type: "forward_targets", asked: 1, query: "", rooms: ["work/!b", "!a", "!c"] });
  expect(ids(forwardList())).toEqual(["work/!b", "!a", "!c"]);
  // Typed on since: the answer for the text before goes, and does not
  // come back when it is told late.
  apply({ type: "ask", kind: "forward_targets", asked: 2, by: "" });
  expect(forwardList()).toEqual([]);
  apply({ type: "forward_targets", asked: 1, query: "", rooms: ["work/!b", "!a", "!c"] });
  expect(forwardList()).toEqual([]);
  apply({ type: "forward_targets", asked: 2, query: "c", rooms: ["!c", "!gone"] });
  // A room no longer known is left out.
  expect(ids(forwardList())).toEqual(["!c"]);
});

test("a message is forwarded from the conversation its page was opened in, whatever is shown when the question is answered", async () => {
  // The question "Forward to …?" stays open until the test answers it.
  let answer: (answer: { action: string }) => void = () => {};
  const show = () => new Promise<{ action: string }>((resolve) => (answer = resolve));
  const app = await open("App.tsx", {
    host: { handlers: { ready: null, act: null } },
    modules: { "nsh/base": { "AlertDialog.show": show } },
  });
  const sent = () =>
    app.host
      .posts()
      .filter((post) => post.name === "act")
      .map((post) => JSON.parse(String(post.data)));
  await app.host.send("event", JSON.stringify(snapshot));
  await app.waitFor("text:Yes!");
  await app.longPress("text:Yes!");
  await app.waitFor("text:Forward…");
  await app.press("text:Forward…");
  await app.waitUntil(() => sent().some((action) => action.type === "forward_targets"));
  const asked = sent().find((action) => action.type === "forward_targets");
  const target = snapshot.snapshot.rooms.find((room: { id: string }) => room.id === "work/!b")!;
  await app.host.send("event", JSON.stringify({ type: "forward_targets", asked: asked.asked, query: "", rooms: [target.id] }));
  await app.waitFor(`text:${target.name}`);
  // While the question is open no step ends: they are begun, and the
  // test looks for itself.
  const pressed = app.press(`text:${target.name}`);
  // Another room opened meanwhile (a notification pressed).
  const opened = app.host.send("event", JSON.stringify({ type: "opened", room: "work/!b", thread: null, pinned: false, draft: "" }));
  const said = app.host.send("event", JSON.stringify({ type: "say", text: "opened meanwhile" }));
  for (let tries = 0; tries < 1500 && !app.shows("text:opened meanwhile"); tries++) {
    await new Promise((resolve) => setTimeout(resolve, 20));
  }
  expect(app.shows("text:opened meanwhile")).toBe(true);
  answer({ action: "ok" });
  await Promise.all([pressed, opened, said]);
  await app.waitUntil(() => sent().some((action) => action.type === "forward"));
  // Rust reads the message where it was shown, and refuses it elsewhere.
  expect(sent().find((action) => action.type === "forward")).toEqual({
    type: "forward",
    event_id: "$2",
    room: "work/!b",
    in_room: "!a",
  });
});
