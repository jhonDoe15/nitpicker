const unused = /a/g;
const searched = 'abc'.search(/b/g);
const split = 'a,b'.split(/,/y);
const tested = /x/g.test('x');
const once = /y/g.exec('y');
const looped = /z/g;
while (looped.exec('zz')) {
  console.log('found');
}
function inner() {
  return /w/gy.test('w');
}
const outer = /v/g;
function elsewhere() {
  return outer.test('v');
}
const matched = 'abc'.match(/b/g);
const replaced = 'abc'.replace(/b/y, 'c');
const constructed = new RegExp('q', 'g');
constructed.test('q');
const called = RegExp('r', 'gy');
called.exec('r');
const sticky = /s/y;
for (const item of ['s', 'ss']) {
  sticky.test(item);
}
const exported = /e/g;
export { exported };
const viaVar = /t/g;
const text = 't';
text.search(viaVar);
const flagged = new RegExp(/u/g, 'y');
flagged.test('u');
const ignored = /i/ims;
ignored.test('I');
const parameter = (value) => value.search(/p/g);
console.log(unused, searched, split, tested, once, inner, elsewhere, matched, replaced, parameter);
