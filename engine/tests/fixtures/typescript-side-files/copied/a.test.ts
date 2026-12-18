import { REGION_A } from './h1';
import { REGION_B } from './h2.js';
it('copies', () => {
  expect(g()).toBe('abc-def');
  expect(g()).toBe('xyz-qq');
  expect(REGION_A).toBeDefined(); expect(REGION_B).toBeDefined();
});
it('counts', () => {
  expect(g()).toBe(4);
  expect(g()).toBe(-10);
  expect(g()).toBe(11);
});
