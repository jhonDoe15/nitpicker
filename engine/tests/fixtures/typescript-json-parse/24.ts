export async function load(file: string) { return JSON.parse(await fs.readFile(file, "utf8")); }
