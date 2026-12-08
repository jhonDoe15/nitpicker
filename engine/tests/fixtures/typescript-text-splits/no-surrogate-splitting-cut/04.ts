export function cut(s: string, text: string, max: number, items: string[], hex: string) {
if (s.length > max) { return s.slice(1, max); } return s;
}