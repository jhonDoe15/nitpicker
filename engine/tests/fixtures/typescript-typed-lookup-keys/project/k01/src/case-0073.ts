const cells = new Map<string, number>();
const seen = new Set<string>();
export function run(row: string, col: string, n: number, id: string, kind: 'a' | 'b', obj: { x: 1 }) {
const flag = n > 0; cells.set(`${String(flag)}-${row}-${col}`, 1);
}