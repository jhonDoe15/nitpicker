import fs from "fs";
const isPage = "window" in globalThis;
export const load = (url) => fetch(url);
