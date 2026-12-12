const TOKEN = /\d+/y;
export function read(text: string) { return text.match(TOKEN); }