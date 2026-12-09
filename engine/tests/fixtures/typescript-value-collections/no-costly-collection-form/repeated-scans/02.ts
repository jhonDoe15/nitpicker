export class C { id = "a"; f(os: R[], rs: R[]) { return os.map(() => rs.filter((r) => r.id === this.id)); } }
type R = { id: string };