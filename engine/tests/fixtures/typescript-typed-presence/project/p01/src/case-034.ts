export function f(x: boolean | null, out: { k?: boolean }) { if (x) { out.k = x; } } f(false, {});
