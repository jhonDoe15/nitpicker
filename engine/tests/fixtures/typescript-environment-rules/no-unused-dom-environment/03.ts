/**
 * @jest-environment jsdom
 */
import 'left-pad';
const format = require('./format');

it('formats', () => {
  expect(format(1)).toBe('1');
});
