const flags = "i";
const WORD = new RegExp("\\w+", flags);
export function has(text: string) { return WORD.test(text); }