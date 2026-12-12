export function cut(s: string, text: string, max: number, items: string[], hex: string) {
if (s.length > max) { return s.substr(0, max); } return s;
}