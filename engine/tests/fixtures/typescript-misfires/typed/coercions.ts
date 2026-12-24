declare function reset(): boolean;
declare function show(...values: unknown[]): number;
type Flags = { on: boolean };

export const afterCall = (o: Flags) => {
  return o.on && reset() && !!o.on;
};
export function eitherCall(o: Flags, y: boolean) {
  return o.on && (y || reset()) && Boolean(o.on);
}
export function negated(o: Flags) {
  return !o.on || reset() || !!o.on;
}
export function sequence(o: Flags) {
  return o.on ? (reset(), !!o.on) : false;
}
export function argument(o: Flags) {
  return o.on ? show(reset(), !!o.on) : 0;
}
export function nested(o: Flags, y: boolean) {
  return o.on && show(reset(), y ? !!o.on : 1);
}
export async function awaited(o: Flags) {
  return o.on && (await null, !!o.on);
}
export function captured() {
  let x = reset();
  const change = () => {
    x = false;
  };
  return x && show(change()) && !!x;
}

export function direct(o: Flags) {
  return o.on && !!o.on;
}
export function callFirst(o: Flags) {
  return reset() && o.on && !!o.on;
}
export function parameter(y: boolean) {
  return y && reset() && !!y;
}
export function callAfter(o: Flags) {
  return o.on ? show(!!o.on, reset()) : 0;
}
export function callInFunction(o: Flags) {
  return o.on ? show(() => reset(), !!o.on) : 0;
}
export function otherBranch(o: Flags, y: boolean) {
  return o.on ? (y ? show() : !!o.on) : 0;
}
