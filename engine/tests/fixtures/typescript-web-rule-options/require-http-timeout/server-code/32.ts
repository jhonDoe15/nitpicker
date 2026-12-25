import fs from "fs";
export const load = (url) => (globalThis.window ? fetch(url) : fs.read(url));
