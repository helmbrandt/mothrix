// SPDX-License-Identifier: MPL-2.0
//
// The moth the room list shows. Each app hands over its own copy
// (`ui/App.tsx` the iPhone's, `desktop/App.tsx` the desktop's): what an
// app imports ships with it, from inside its own folder, so no file of
// `src/` that the desktop uses too may import a picture of `ui/`.

import type { ImageAsset } from "nsh";

let picture: ImageAsset | undefined;

/** The moth to show (before the room list is drawn). */
export function useMoth(moth: ImageAsset) {
  picture = moth;
}

/** The moth, if the app handed one over. */
export function moth(): ImageAsset | undefined {
  return picture;
}
