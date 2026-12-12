let sep = ",";
function parts(text: string) { return text.split(sep); }
export function f(items: Finding[]) { return items.map((item) => parts(item.message)); }