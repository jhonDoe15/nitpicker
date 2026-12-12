export function cut(s: string, text: string, max: number, items: string[], hex: string) {
return items.length > max ? items.slice(0, max) : items;
}