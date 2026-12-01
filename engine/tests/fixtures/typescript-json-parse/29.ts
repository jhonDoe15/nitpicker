export function load() { const saved = sessionStorage.getItem("k"); return JSON.parse(saved ?? "[]"); }
