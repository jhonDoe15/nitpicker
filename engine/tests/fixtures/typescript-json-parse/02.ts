export function load(migrationsJsonPath: string) { return JSON.parse(readFileSync(migrationsJsonPath, "utf8")); }
