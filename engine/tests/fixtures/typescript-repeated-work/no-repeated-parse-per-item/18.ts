function oneLine(text: string) { return text.replace(/\s+/gu, " ").trim(); }
export function f(items: Finding[]) { items.forEach((item) => { print(oneLine(item.kind)); }); }
declare function print(text: string): void;