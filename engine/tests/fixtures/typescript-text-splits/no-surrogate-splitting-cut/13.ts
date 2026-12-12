export function cut(s: string, text: string, max: number, items: string[], hex: string) {
return s.length > max ? s.substring(0, max - 3) + "..." : s;
}