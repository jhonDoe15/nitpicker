let counter = 0;
for (let index = 0; index < 3; index += 1) {
  counter += index;
}
for (let key in {}) {}
for (let item of []) {}
declare let ambient: number;
const fixed = 1;
var loose = 2;
export let exported = counter + fixed + loose;
let first = 1,
  second = 2;
using handle = null;
