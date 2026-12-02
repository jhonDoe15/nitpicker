export function load(file: string) { return fs.promises.readFile(file, "utf8").then((text) => JSON.parse(text)).catch(() => undefined); }
