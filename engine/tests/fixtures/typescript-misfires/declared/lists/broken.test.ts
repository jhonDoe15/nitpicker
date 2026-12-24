import { BROKEN } from './broken';
import { GONE } from './gone';

export function unknown() {
  expect(BROKEN).toContain('a');
  expect(GONE).toContain('a');
}
