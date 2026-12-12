function oneLine(text: string) { return text.replace(/\s+/gu, " ").trim(); }
export function f(items: Finding[]) { return items.map((item) => oneLine(pick(item).message)); }
declare function pick(item: Finding): Finding;