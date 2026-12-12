const TOKEN = /\d+/y;
export function read(text: string) { return TOKEN.test(text); }