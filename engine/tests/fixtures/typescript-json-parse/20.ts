export function load(packageJsonPath: string) { return JSON.parse(readFileSync(packageJsonPath, "utf8")); }
