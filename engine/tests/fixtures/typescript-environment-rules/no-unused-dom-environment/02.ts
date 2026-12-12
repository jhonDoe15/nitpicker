// @vitest-environment jsdom
import { total } from '../src/total';

it('totals', () => {
  expect(total([1, 2])).toBe(3);
});
