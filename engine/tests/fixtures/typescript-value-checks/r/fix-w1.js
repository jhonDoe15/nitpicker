const n = f(), M = Math.max(1, 2);
with ("x".repeat(n - M)) {}
with (o) { "x".repeat(n - M); }
