export function cut(s: string, text: string, max: number, items: string[], hex: string) {
return s.length > 1 ? s.slice(0, -1) : s;
}