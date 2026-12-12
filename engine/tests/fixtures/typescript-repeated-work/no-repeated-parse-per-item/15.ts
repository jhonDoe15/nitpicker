function splitRoute(text: string) { const [head = "", body = ""] = text.split(" | "); return { head, body }; }
function wrapped(text: string) { return splitRoute(splitRoute(text).head); }
export function f(items: Finding[]) { return items.map((item) => wrapped(item.message)); }