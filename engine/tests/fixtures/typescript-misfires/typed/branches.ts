declare function reset(): boolean;
declare function show(...values: unknown[]): boolean;
type Box = { n: number; m: number };

export function sequence(o: Box, y: boolean) {
  return o.n === 1 ? (reset(), o.n === 1 || y) : false;
}
export function laterOperand(o: Box) {
  return o.n === 1 ? reset() && o.n === 1 : false;
}
export function negatedChain(o: Box, y: boolean) {
  return o.n === 1 ? !(reset() || o.n === 1) && y : false;
}
export function innerChain(o: Box, y: boolean) {
  return o.n === 1 ? y && (reset() || o.n === 1) : false;
}
export function laterArgument(o: Box, y: boolean) {
  return o.n === 1 ? show(reset(), o.n === 1 || y) : false;
}
export function assigned(o: Box) {
  return o.n === 1 ? show((o.n = 2), o.n === 1 ? 1 : 2) : false;
}
export function innerTest(o: Box) {
  return o.n === 1 ? (reset() ? (o.n === 1 ? 1 : 2) : 3) : 4;
}

export function direct(o: Box, y: boolean) {
  return o.n === 1 ? o.n === 1 || y : false;
}
export function callAfter(o: Box) {
  return o.n === 1 ? o.n === 1 || reset() : false;
}
export function callInFunction(o: Box, y: boolean) {
  return o.n === 1 ? show(() => reset(), o.n === 1 || y) : false;
}
export function otherBranch(o: Box, y: boolean) {
  return o.n === 1 ? (o.m === 2 ? reset() : o.n === 1 || y) : false;
}
export function parameter(n: number) {
  return n === 1 ? show(reset(), n === 1 || reset()) : false;
}
export function repeatedInChain(o: Box) {
  return o.n === 1 ? (o.n === 1 || reset()) && o.n === 1 : false;
}
