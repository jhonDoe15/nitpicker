export function load() { return JSON.parse(readFileSync(new URL("./data.json", import.meta.url), "utf8")); }
