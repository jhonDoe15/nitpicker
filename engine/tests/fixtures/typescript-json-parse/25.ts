export async function load(file: string) { const text = await fs.promises.readFile(file, "utf8"); return JSON.parse(text); }
