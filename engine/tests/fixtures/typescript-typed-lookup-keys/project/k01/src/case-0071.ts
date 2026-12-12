const cells = new Map<string, number>();
const seen = new Set<string>();
export function run(row: string, col: string, n: number, id: string, kind: 'a' | 'b', obj: { x: 1 }) {
const keyed: Map<string, number>[] = [cells]; keyed[0].set(`${row}-${col}`, 1);
}