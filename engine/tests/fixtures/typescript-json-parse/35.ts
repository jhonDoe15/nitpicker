export function load(file: string) { try { run(); } catch { return JSON.parse(readFileSync(file, "utf8")); } }
