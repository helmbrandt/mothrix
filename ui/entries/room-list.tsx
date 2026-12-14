// SPDX-License-Identifier: MPL-2.0
//
// A test's entry (ui/roomlist.test.tsx): the room list alone, as the
// iPhone's first page, over the bridge as the app starts it.

import { mount } from "nsh";
import { createNavStack, NavStack } from "nsh/base";
import { start } from "../src/bridge";
import { RoomList } from "../src/RoomList";

function Rooms() {
  const nav = createNavStack<{ name: "rooms" }>([{ name: "rooms" }]);
  start();
  return <NavStack state={nav} class="flex-1">{() => <RoomList onSettings={() => {}} onSearch={() => {}} />}</NavStack>;
}

mount(Rooms);
