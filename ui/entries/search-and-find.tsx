// SPDX-License-Identifier: MPL-2.0
//
// A test's entry (ui/find.test.tsx): the search page and "Find a room"
// at once, as the desktop keeps the search page under "Find a room"
// (Ctrl+K over it), over the bridge as the app starts it.

import { mount, View } from "nsh";
import { createNavStack, NavStack } from "nsh/base";
import { start } from "../src/bridge";
import { FindRoom, SearchPage } from "../src/Search";

function Both() {
  const search = createNavStack<{ name: "search" }>([{ name: "search" }]);
  const find = createNavStack<{ name: "find" }>([{ name: "find" }]);
  start();
  return (
    <View class="flex-1 flex-row">
      <NavStack state={search} class="flex-1">{() => <SearchPage everywhere={true} />}</NavStack>
      <NavStack state={find} class="flex-1">{() => <FindRoom onDone={() => {}} />}</NavStack>
    </View>
  );
}

mount(Both);
