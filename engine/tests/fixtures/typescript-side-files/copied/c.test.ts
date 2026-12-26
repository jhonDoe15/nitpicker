import { REGION_A } from './index';
it('copies', () => {
  expect(g()).toBe('abc-def');
  expect(REGION_A).toBeDefined();
});
