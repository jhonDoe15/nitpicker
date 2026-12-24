import fs from "fs";
export const load = (url) => (typeof window === "undefined" ? fs.read(url) : fetch(url));
