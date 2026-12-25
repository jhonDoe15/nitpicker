import path from 'node:path';
import { expect, it } from 'vitest';
import { showCommandOf } from './show-command.mts';

const here = process.cwd();
const parent = path.dirname(here);

it.each([
  ['reports/quality/diff/report.txt', { snapshot: false }, ''],
  ['reports/quality/snapshot/report.txt', { snapshot: true }, ' --all'],
  [`${parent}/reports/quality/diff/report.txt`, { snapshot: false, projectRoot: parent }, ''],
  [
    'web/reports/quality/diff/report.txt',
    { snapshot: false, projectRoot: path.join(here, 'web') },
    ' --output web/reports/quality/diff',
  ],
  ['out/report.txt', { snapshot: true }, ' --all --output out'],
  [
    "ci's out/reports/quality/diff/report.txt",
    { snapshot: false },
    String.raw` --output 'ci'\''s out/reports/quality/diff'`,
  ],
])('names the folder of %s when a plain show would not find it', (file, run, rest) => {
  expect(showCommandOf(file, run)).toBe(`npx nitpicker show${rest}`);
});
