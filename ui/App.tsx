// SPDX-License-Identifier: MPL-2.0
//
// mothrix's iPhone screens in nsh: the room list, conversations, threads,
// room info, search and settings on a native navigation stack. Rust
// decides what is open; these only show and ask.

import { computed, mount, Text, View } from "nsh";
import { createNavStack, NavStack } from "nsh/base";
import moth from "./assets/moth.png";
import { accounts, start, started } from "./src/bridge";
import { useMoth } from "./src/moth";
import { RoomList } from "./src/RoomList";
import { Welcome } from "./src/Settings";
import { followOpened, Notice, type Page, page, showRecoveryKey, tellWentBack } from "./src/Shell";
import { Asking } from "./src/Ask";
import { VerifySheet } from "./src/Verify";
import { followTheme } from "./src/theme";

type Route = { name: "rooms" } | Page;

function App() {
  const root: Route = { name: "rooms" };
  const nav = createNavStack<Route>([root]);
  useMoth(moth);
  followTheme();
  start();
  // What Rust opened comes on top; a new recovery key shows in the settings.
  followOpened(nav, root);
  showRecoveryKey(nav, () => nav.push({ name: "settings" }));

  // Only whether there is an account: the accounts are told anew with
  // every change of one (its sync's state, so each time the app comes
  // back), and read as they are here, every page was made again then,
  // the conversation shown with them.
  const signedOut = computed(() => accounts().length === 0);
  return (
    <View class="flex-1 bg-background">
      {() =>
        !started() ? (
          <View class="flex-1 items-center justify-center gap-3">
            <Text class="text-3xl font-semibold text-primary">mothrix</Text>
            <Text class="text-muted-foreground">starting…</Text>
          </View>
        ) : signedOut() ? (
          <Welcome />
        ) : (
          <NavStack
            state={nav}
            class="flex-1"
            onChange={tellWentBack}
          >
            {(route) =>
              route.name === "rooms" ? (
                <RoomList
                  onSettings={() => nav.push({ name: "settings" })}
                  onSearch={() => nav.push({ name: "search", everywhere: true })}
                />
              ) : (
                page(route, nav, () => nav.popToRoot())
              )
            }
          </NavStack>
        )
      }
      <VerifySheet />
      <Notice class="left-4 right-4" style={{ bottom: 96 }} />
      <Asking />
    </View>
  );
}

mount(App);
