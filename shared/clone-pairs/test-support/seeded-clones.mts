type Side = { readonly file: string; readonly line: number; readonly endLine: number };
export type SeededClone = { readonly first: Side; readonly second: Side; readonly lines: number };

const MULTIPLIER = 1_103_515_245;
const INCREMENT = 12_345;
const MODULUS = 2 ** 31;
const SHORTEST_CLONE = 6;
const LENGTH_SPREAD = 30;
const FILE_LINES = 300;

type Next = (limit: number) => number;

function seeded(seed: number): Next {
  let state = seed;
  return (limit) => {
    state = (state * MULTIPLIER + INCREMENT) % MODULUS;
    return state % limit;
  };
}

function sideOf(next: Next, files: number, lines: number): Side {
  const line = 1 + next(FILE_LINES);
  return { file: `gen/Mapper${String(next(files))}Example.java`, line, endLine: line + lines - 1 };
}

function cloneOf(next: Next, files: number): SeededClone {
  const lines = SHORTEST_CLONE + next(LENGTH_SPREAD);
  return { first: sideOf(next, files, lines), second: sideOf(next, files, lines), lines };
}

export function seededClones(count: number, files: number, seed: number): SeededClone[] {
  const next = seeded(seed);
  return Array.from({ length: count }, () => cloneOf(next, files));
}

export function overlaps(left: Side, right: Side): boolean {
  return left.file === right.file && left.line <= right.endLine && right.line <= left.endLine;
}

export function sameSides(left: SeededClone, right: SeededClone): boolean {
  return (
    (overlaps(left.first, right.first) && overlaps(left.second, right.second)) ||
    (overlaps(left.first, right.second) && overlaps(left.second, right.first))
  );
}
