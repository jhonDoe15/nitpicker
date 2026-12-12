const WORD = /\w+/g;
export function words(text: string) { const found: string[] = []; let match; while ((match = WORD.exec(text)) !== null) { found.push(match[0]); } return found; }