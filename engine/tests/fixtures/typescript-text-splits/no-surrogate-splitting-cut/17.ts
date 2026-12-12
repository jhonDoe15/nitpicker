export function cut(s: string, text: string, max: number, items: string[], hex: string) {
if (s.length <= max) { return s; } return s.slice(0, max);
}