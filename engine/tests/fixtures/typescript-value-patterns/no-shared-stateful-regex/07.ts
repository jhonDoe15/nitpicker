const WORD = /\w+/g;
export function clean(text: string) { return text.replace(WORD, ''); }