const cells = new Map<string, number>();
const seen = new Set<string>();
export function run(row: string, col: string, n: number, id: string, kind: 'a' | 'b', obj: { x: 1 }) {
const o2: { a: string } = { a: row }; cells.set(`${o2}|${n}`, 1);
}