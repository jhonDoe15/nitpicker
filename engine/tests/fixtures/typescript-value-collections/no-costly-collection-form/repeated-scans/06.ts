export function f(os: R[], rs: R[]) { const seen = rs.map((r) => r.id); for (const o of os) { if (seen.includes(o.id)) [seen[0]] = ["a"]; } }
type R = { id: string };