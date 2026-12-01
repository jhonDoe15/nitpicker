export function load(file: string) { try { run(); } finally { return JSON.parse(readFileSync(file, "utf8")); } }
