export function load(file: string) { const read = () => { try { return 1; } catch { return 2; } }; return JSON.parse(readFileSync(file, "utf8")); }
