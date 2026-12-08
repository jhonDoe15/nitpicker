export function cut(s: string, text: string, max: number, items: string[], hex: string) {
if (s.length > max) { const units = s.charCodeAt(max - 1); return s.slice(0, max - Number(units > 0)); } return s;
}