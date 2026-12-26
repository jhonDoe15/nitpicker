import fs from "fs";
const found = globalThis.config ?? "window" in settings;
export const load = (url) => fetch(url);
