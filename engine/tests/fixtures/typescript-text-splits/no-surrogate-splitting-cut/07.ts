export function cut(s: string, text: string, max: number, items: string[], hex: string) {
return s.length > 10 ? text.slice(0, 10) : text;
}