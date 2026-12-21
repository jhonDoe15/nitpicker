import { expect, it } from 'vitest';
import { select } from './select.mts';

const FILES: Readonly<Record<string, string>> = {
  'core/fixtures/app/test/wiring.test.mjs': "import { main } from '../src/main.mjs';",
  'core/fixtures/app/src/main.mjs': "import './pad.cjs';",
  'core/fixtures/app/src/pad.cjs': '',
  'core/leaf.mts': '',
};

function unitSelectedBy(changed: string): readonly string[] {
  return select([changed], Object.keys(FILES), {
    areas: { runAll: [], runAllRoots: [], setupFiles: {}, rules: [] },
    complete: true,
    read: (file) => FILES[file] ?? '',
  }).unit;
}

it('follows the imports of a test inside a fixture project to the sources of that project', () => {
  expect(unitSelectedBy('core/fixtures/app/src/pad.cjs')).toEqual([
    'core/fixtures/app/test/wiring.test.mjs',
  ]);
});
