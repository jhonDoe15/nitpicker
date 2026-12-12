const WORD = /\w+/g;
export function first(text: string) { WORD.lastIndex = 0; return WORD.exec(text); }