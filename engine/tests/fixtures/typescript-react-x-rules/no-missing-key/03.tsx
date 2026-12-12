type Pair = [string, JSX.Element];
interface Shelf { rows: (Pair)[]; one: (Pair) }
declare const label: string;
export const a: (Pair) = [label, <a />];
export const b: (Pair)[] = [[label, <a />, 1]];
export const c = [[label, <a />, 2]] as Array<(Pair)>;
export const d = [[label, <a />, 3]] as readonly (readonly [string, JSX.Element])[];
export const e: Shelf = { rows: [[label, <a />, 4]], one: [label, <a />, 5] };
const list: ([string, JSX.Element])[] = [];
list.push([label, <a />, 6]);
export function f<L>(L: Pair[]) { L.push([label, <a />, 7]); }
export const g = [[label, <a />, 8]] as (string)[][];
