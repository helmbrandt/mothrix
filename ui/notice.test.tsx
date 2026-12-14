// SPDX-License-Identifier: MPL-2.0
//
// What is said over the pages: a notice goes when pressed; one said to
// stay (the desktop's engine ended, so nothing done reaches Rust any
// more) has a box of its own, which a press does not end and a later
// notice does not replace.

import { expect, open, test } from "nsh/test";
import snapshot from "../ios/MothrixTests/Fixtures/snapshot.json";

test("a notice that stays is not ended by a press, nor by a later notice and its end", async () => {
  const app = await open("App.tsx", { host: { handlers: { ready: null, act: null } } });
  await app.host.send("event", JSON.stringify(snapshot));
  await app.waitFor("text:Yes!");
  await app.host.send("event", JSON.stringify({ type: "say", text: "mothrix-engine ended (code 1).", stays: true }));
  await app.waitFor("id:lasting");
  expect(app.shows("text:mothrix-engine ended (code 1).")).toBe(true);
  // Nothing hears a press on it (the step may refuse it for that).
  await app.press("id:lasting").catch(() => {});
  await app.press("text:mothrix-engine ended (code 1).").catch(() => {});
  expect(app.shows("text:mothrix-engine ended (code 1).")).toBe(true);
  // A later notice shows beside it, and goes alone when pressed.
  await app.host.send("event", JSON.stringify({ type: "say", text: "Saved: photo.jpg" }));
  await app.waitFor("text:Saved: photo.jpg");
  expect(app.shows("text:mothrix-engine ended (code 1).")).toBe(true);
  await app.press("text:Saved: photo.jpg");
  await app.waitUntil(() => !app.shows("text:Saved: photo.jpg"));
  expect(app.shows("id:lasting")).toBe(true);
  expect(app.shows("text:mothrix-engine ended (code 1).")).toBe(true);
});
