export function f(os: R[], rs: R[]) { return os.map((o) => rs.filter((r) => r.id === os[0]!.id)); }
type R = { id: string };