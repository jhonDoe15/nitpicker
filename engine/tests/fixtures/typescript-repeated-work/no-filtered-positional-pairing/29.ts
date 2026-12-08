import { zip } from "lodash";
export function f(a: number[], b: number[]) { return zip(a.filter((x) => x > 0), b); }