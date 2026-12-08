function oneLine(text: string) { return text.replace(/\s+/gu, " ").trim(); }
export function f() { return [{ message: "a" }].map((item) => oneLine(item.message)); }