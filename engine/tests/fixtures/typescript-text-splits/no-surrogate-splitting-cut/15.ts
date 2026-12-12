export function cut(s: string, text: string, max: number, items: string[], hex: string) {
if (s.length > max) { s = s.substring(0, max - 3) + "..."; } return s;
}