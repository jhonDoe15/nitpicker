type S = { mode?: boolean }; export function g(s: S) { s.mode = false; } export function f(s: S) { return s.mode || "on"; }
