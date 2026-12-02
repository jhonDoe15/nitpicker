export async function load(file: string) { try { const text = await fs.readFile(file, "utf8"); return JSON.parse(text); } catch (error) { log(error); return {}; } }
