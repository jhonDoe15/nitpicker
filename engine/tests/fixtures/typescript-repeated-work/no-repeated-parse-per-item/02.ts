function upper(text: string) { return text.toUpperCase(); }
export function f(items: Finding[]) { return items.map((item) => upper(item.message)); }