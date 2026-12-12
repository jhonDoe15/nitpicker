const WORD = /\w+/g;
export function count(text: string, limit: number) { let total = 0; while (total < limit && WORD.test(text)) { total += 1; } return total; }