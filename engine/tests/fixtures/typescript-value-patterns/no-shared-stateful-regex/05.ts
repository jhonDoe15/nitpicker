const WORD = /\w+/g;
export function words(text: string) { return [...text.matchAll(WORD)].map((match) => match[0]); }