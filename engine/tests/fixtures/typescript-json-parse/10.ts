export function load(file: string) { try { return [1].map(() => JSON.parse(readFileSync(file, "utf8"))); } catch { return []; } }
