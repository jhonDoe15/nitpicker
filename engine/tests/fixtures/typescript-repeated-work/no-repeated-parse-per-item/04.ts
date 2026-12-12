export function f(items: Finding[]) { return items.map((item) => parse(item.message)); }
declare function parse(text: string): string[];