export function load() { try { return JSON.parse(localStorage.getItem("k") ?? "{}"); } catch { return {}; } }
