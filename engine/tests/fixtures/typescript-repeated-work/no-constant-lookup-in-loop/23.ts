const SELECTOR = "[data-total]";
export function f(rows: string[]) { return rows.map((row) => row + ":" + String(window.document.querySelector(SELECTOR)?.id)); }