function oneLine(text: string) { return text.replace(/\s+/gu, " ").trim(); }
export function f(items: Finding[], other: Finding) { return items.map((item) => oneLine(other.message)); }