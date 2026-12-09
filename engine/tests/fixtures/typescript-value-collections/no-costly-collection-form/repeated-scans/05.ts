export function f(os: R[], rs: R[]) { const seen = rs.map((r) => r.id); return os.some((o, i, all) => seen.includes(all[0]!.id)); }
type R = { id: string };