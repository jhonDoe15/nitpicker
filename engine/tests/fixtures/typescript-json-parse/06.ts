export function load(file: string) { try { return JSON.parse(readFileSync(file, "utf8")); } catch { return undefined; } }
