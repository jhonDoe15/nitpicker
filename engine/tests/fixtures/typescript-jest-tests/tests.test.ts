import { helper } from './__mocks__/helper';
const mocked = require('../__mocks__/data');

// it('commented out', () => {});
/*
 describe('block', () => {
 });
*/
// a note about tests
describe('suite', () => {
  it.only('focused', () => {
    expect(helper(mocked)).toBe(1);
  });
  fit('focused by name', () => {
    expect(1).toBe(1);
  });
  it.skip('skipped', () => {
    expect(1).toBe(1);
  });
  xit('skipped by name', () => {
    expect(1).toBe(1);
  });
  it('missing function');
  it.todo('later');
  test('kept', async () => {
    await import('./__mocks__/lazy');
    pending();
  });
});
fdescribe('focused suite', () => {});
xdescribe('skipped suite', () => {});
