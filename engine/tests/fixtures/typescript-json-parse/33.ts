export function load(file: string) { try { run(); } finally { cleanup(); } return JSON.parse(readFileSync(file, "utf8")); }
