const cells = new Map<string, number>();
const seen = new Set<string>();
export function run(row: string, col: string, n: number, id: string, kind: 'a' | 'b', obj: { x: 1 }) {
const arr: number[] = []; arr[`${row}-${col}` as unknown as number] = 1;
}