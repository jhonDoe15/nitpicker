const WORD = new RegExp(/\w+/g);
export function first(text: string) { return WORD.exec(text); }