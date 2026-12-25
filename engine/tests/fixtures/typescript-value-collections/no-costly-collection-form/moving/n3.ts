export async function w(n: N, id: string) { while (Date.now() < end()) { if ((n.requests ?? []).some((r) => r.id === id)) return true; await delay(50); } return false; }
