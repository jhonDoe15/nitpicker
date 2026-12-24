import { DEFAULT_LEVEL, REPORT_PATH } from './levels';
it('copies', () => {
  expect(load({ preset: 'strict' })).toBeDefined();
  expect(load({ level: 'strict' })).toBeDefined();
  expect(load({ target: 'reports/latest' })).toBeDefined();
  expect(load('strict')).toBeDefined();
  expect([DEFAULT_LEVEL, REPORT_PATH]).toBeDefined();
});
