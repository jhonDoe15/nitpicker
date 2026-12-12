const WORD = /\w+/g;
export function has(text: string) { try { return WORD.test(text); } finally { WORD.lastIndex = 0; } }