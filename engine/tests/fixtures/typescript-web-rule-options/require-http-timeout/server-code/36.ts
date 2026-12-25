import fs from "fs";
globalThis.window = makeWindow();
export const load = (url) => fetch(url);
