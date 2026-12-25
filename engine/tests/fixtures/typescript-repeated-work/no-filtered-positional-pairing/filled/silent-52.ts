import { zip } from "lodash"; export function f(all: number[]) { const cuts = all.filter(Boolean); return zip(cuts, [...cuts, 0]); }
