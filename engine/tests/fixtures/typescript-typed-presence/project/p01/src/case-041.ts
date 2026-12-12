type Props = { (): void; own?: boolean }; export function g(p: Props) { p.own = false; } export function f(p: Props) { return p.own ? Boolean(p.own) : p.length !== 1; }
