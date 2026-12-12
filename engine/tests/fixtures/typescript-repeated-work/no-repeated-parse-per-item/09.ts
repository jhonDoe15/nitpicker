let count = 0;
function counted(text: string) { count += 1; return text.split(","); }
export function f(items: Finding[]) { return items.map((item) => counted(item.message)); }