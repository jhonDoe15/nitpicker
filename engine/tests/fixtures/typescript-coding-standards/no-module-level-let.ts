let counter = 0;
export let total = 1;
declare let ambient: number;
export declare let exported: string;
let first = 1,
  second = 2;

const fixed = 3;
var legacy = 4;

export function work(): number {
  let local = 0;
  {
    let inner = 1;
    local += inner;
  }
  for (let index = 0; index < 3; index += 1) {
    local += index;
  }
  return local + fixed + legacy;
}
