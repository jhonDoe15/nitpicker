export function cut(s: string, text: string, max: number, items: string[], hex: string) {
return s.length > max ? Array.from(s).slice(0, max).join("") : s;
}