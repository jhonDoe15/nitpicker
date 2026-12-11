export function f(o: { ready: boolean; start(): boolean }) { if (o.ready && o.start()) { if (o.ready) return 1; } return 0; }
