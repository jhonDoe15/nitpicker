const cells = new Map<string, number>();
const seen = new Set<string>();
export function run(row: string, col: string, n: number, id: string, kind: 'a' | 'b', obj: { x: 1 }) {
const log = { get(k: string) { return k; } }; log.get(`${row}-${col}`);
}