const WORD = new RegExp("\\w+", "gu");
export function first(text: string) { return WORD.exec(text); }