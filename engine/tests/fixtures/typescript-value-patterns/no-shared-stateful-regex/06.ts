const WORD = /\w+/g;
export function words(text: string) { return text.match(WORD) ?? []; }