export function load() { return JSON.parse(readFileSync("package.json", "utf8")); }
