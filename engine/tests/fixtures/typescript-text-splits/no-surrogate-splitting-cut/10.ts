export function cut(s: string, text: string, max: number, items: string[], hex: string) {
return s.length < max ? s.slice(0, max) : s;
}