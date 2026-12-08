const key = "trim";
function bracket(text: string) { return text[key](); }
export function f(items: Finding[]) { return items.map((item) => bracket(item.message)); }