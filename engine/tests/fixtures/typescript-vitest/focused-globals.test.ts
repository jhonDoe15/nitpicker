it.only('a', () => {});
test.only('b', () => {});
describe.only('c', () => {});
fit('d', () => {});
fdescribe('e', () => {});
it.only?.('f', () => {});
(it.only)('g', () => {});
it.only!('h', () => {});
it('i', { only: true }, () => {});
test('j', { only: false }, () => {});
describe('k', { 'only': true }, () => {});
it('l', { only: true, only: false }, () => {});
it('m', { only: 'true' }, () => {});
it('n', { ...options, only: true }, () => {});
it('o', { [only]: true }, () => {});
it.concurrent.only('p', () => {});
test.only.each([1])('q', () => {});
test.each([1]).only('r', () => {});
describe.each([1]).only('s', () => {});
test.skip.only('t', () => {});
test['only']('u', () => {});
test?.only('v', () => {});
it.only.runIf(true)('w', () => {});
it.runIf(true).only('x', () => {});
it.skipIf(1).only('y');
it.todo.only('z');
test.only`aa`(() => {});
bench.only('ab', () => {});
suite.only('ac', () => {});
foo(it.only);
const held = it.only;
function nested() {
  it.only('ad', () => {});
}
describe.only('ae', () => {
  it.only('af', () => {});
});
