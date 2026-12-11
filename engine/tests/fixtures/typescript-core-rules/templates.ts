export const plain = `x\ny`;
export const raw = String.raw`p\nq`;
export const invalid = String.raw`p\1q\n`;
export const escaped = String.raw`p\\x\n`;
export const brace = String.raw`\u{110000}\n`;
export const inside = String.raw`\u{10FFFF}\n`;
export const short = String.raw`\x4\n`;
export const lines = `first
second`;
