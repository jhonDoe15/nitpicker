export function load(file: string) { return JSON.parse(readFileSync(file).toString()); }
