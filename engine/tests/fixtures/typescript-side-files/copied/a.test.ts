import { REGION_A } from './h1';
import { REGION_B } from './h2.js';
it('copies', () => {
  expect(g()).toBe('abc-def');
  expect(g()).toBe('xyz-qq');
  expect(REGION_A).toBeDefined(); expect(REGION_B).toBeDefined();
});
