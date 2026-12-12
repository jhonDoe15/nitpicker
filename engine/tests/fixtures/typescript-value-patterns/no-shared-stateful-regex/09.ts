const TOKEN = /\d+/y;
export function read(text: string, at: number) { TOKEN.lastIndex = at; return TOKEN.exec(text); }