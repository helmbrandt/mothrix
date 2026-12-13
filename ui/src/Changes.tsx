// SPDX-License-Identifier: MPL-2.0
//
// What each release brought: the CHANGELOG.md Rust was built with,
// newest first, this program's version marked. Rust reads the file and
// its Markdown; this page draws it.

import { openUrl, Scroll, Text, View } from "nsh";
import { ask, changelog, type ChangelogLine } from "./bridge";
import { runClass } from "./Conversation";
import { Page } from "./Page";
import { header } from "./theme";

export function ChangesPage() {
  ask("changelog");
  return (
    <Page headerStyle={header()} title="What's new" headerBackTitle="">
      <Scroll class="flex-1 bg-background" contentClass="px-4 pb-12">
        <View selectable>{() => {
          const releases = changelog();
          if (!releases) return <Text class="pt-6 text-center text-muted-foreground">Loading…</Text>;
          return releases.map((release) => (
            <View class="pt-6 gap-1.5">
              <View class="flex-row items-center gap-2">
                <Text class="text-[22px] font-semibold text-foreground">{release.version}</Text>
                {release.running ? (
                  <View class="rounded-full bg-primary px-2 py-0.5">
                    <Text class="text-[12px] font-semibold text-primary-foreground">this one</Text>
                  </View>
                ) : null}
              </View>
              {release.lines.map((line) => <Line line={line} />)}
            </View>
          ));
        }}</View>
      </Scroll>
    </Page>
  );
}

function Line(props: { line: ChangelogLine }) {
  const line = props.line;
  const runs = (
    <Text class={`text-[16px] leading-[22px] text-foreground ${line.type === "heading" ? "font-semibold" : ""}`}>
      {line.runs.map((run) =>
        run.link ? (
          <Text class={`${runClass(run.styles)} underline text-primary`} onPress={() => openUrl(run.link!)}>
            {run.text}
          </Text>
        ) : (
          <Text class={runClass(run.styles)}>{run.text}</Text>
        ),
      )}
    </Text>
  );
  if (line.type === "heading") return <View class="pt-2">{runs}</View>;
  if (line.type === "text") return runs;
  return (
    <View class={`flex-row gap-2 ${line.depth > 0 ? "pl-5" : ""}`}>
      <Text class="text-[16px] leading-[22px] text-muted-foreground">•</Text>
      <View class="flex-1">{runs}</View>
    </View>
  );
}
