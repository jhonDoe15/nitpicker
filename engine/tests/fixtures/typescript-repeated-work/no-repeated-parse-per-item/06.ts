function oneLine(text: string) { return text.replace(/\s+/gu, " ").trim(); }
export function f(item: Finding) { return oneLine(item.message); }