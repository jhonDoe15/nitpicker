function f(names, key) { const set = new Set(names.map((n) => n.toLowerCase())); return set.has(key.toLowerCase()); }
