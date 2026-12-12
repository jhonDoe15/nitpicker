export function cut(s: string, text: string, max: number, items: string[], hex: string) {
return max < s.length ? s.slice(0, max) : s;
}