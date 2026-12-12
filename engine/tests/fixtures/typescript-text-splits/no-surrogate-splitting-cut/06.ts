export function cut(s: string, text: string, max: number, items: string[], hex: string) {
return hex.length > max ? hex.slice(0, max) : hex;
}