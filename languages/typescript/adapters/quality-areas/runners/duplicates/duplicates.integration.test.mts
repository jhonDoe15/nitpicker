import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import { PACKAGE_ROOT } from '../../../../../../core/tooling/tool-resolution.mts';
import { testOptions } from '../../../test-runners/test-support/test-options.mts';
import { runDuplicates } from './duplicates.mts';

const tree = scratchTrees('duplicates-runner-');

function findings(files: Readonly<Record<string, string>>): unknown[] {
  return runDuplicates(
    testOptions({
      projectRoot: tree(files),
      policyRoot: PACKAGE_ROOT,
      analyzerName: 'duplicates',
      kind: 'duplicates',
      environment: process.env,
    }),
  ).map(({ rule }) => rule);
}

const COPIED = `export function openOrders(orders, limit) {
  const open = orders.filter((order) => order.state === 'open' && !order.archived);
  const sorted = open.toSorted((left, right) => right.total - left.total);
  const shown = sorted.slice(0, limit).map((order) => ({ id: order.id, total: order.total }));
  const total = shown.reduce((sum, order) => sum + order.total, 0);
  console.info('orders', shown.length, total);
  return { shown, total, more: sorted.length > limit };
}
`;

function copiedUnder(sourceRoot: string, first: string, second: string): unknown[] {
  const policy = tree({ 'policy.json': JSON.stringify({ layout: { sourceRoots: [sourceRoot] } }) });
  vi.stubEnv('NITPICKER_POLICY', path.join(policy, 'policy.json'));
  return findings({ 'package.json': '{}', [first]: COPIED, [second]: COPIED }).filter(
    (rule) => rule === 'duplicate-clone',
  );
}

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('the duplicates of a project whose source folder is the project itself', () => {
  it.each([
    ['in a named folder, to compare with', 'lib', 'lib/web.ts', 'lib/mail.ts'],
    ['next to package.json', '.', 'web.ts', 'mail.ts'],
    ['in its folders', '.', 'lib/web.ts', 'jobs/mail.ts'],
  ])('are found %s', (_place, sourceRoot, first, second) => {
    expect(copiedUnder(sourceRoot, first, second)).toEqual(['duplicate-clone']);
  });

  it.each([
    ['a hidden folder, which holds tool output', 'web.ts', '.cache/web.ts'],
    ['a hidden folder further down', 'lib/web.ts', 'lib/.cache/web.ts'],
    ['installed packages', 'web.ts', 'node_modules/web/index.ts'],
  ])('are not looked for in %s', (_place, first, second) => {
    expect(copiedUnder('.', first, second)).toEqual([]);
  });
});

describe('the duplicates of a project', () => {
  it('are not looked for without a source folder', () => {
    expect(findings({ 'package.json': '{}' })).toEqual([]);
  });

  it.each([
    ['holds no code', { 'src/notes.md': 'text\n' }],
    [
      'holds only empty files and comments',
      { 'src/a.ts': '', 'src/b.ts': '// later\n/* or\n never */\n' },
    ],
    [
      'holds only files that jscpd is not asked to read',
      { 'src/a.js': COPIED, 'src/b.js': COPIED },
    ],
    [
      'holds only files that git ignores',
      { '.git/HEAD': '', '.gitignore': 'src/\n', 'src/a.ts': COPIED },
    ],
  ])('are none, with no renamed copy either, where a source folder %s', (_content, files) => {
    expect(findings(files)).toEqual([]);
  });
});
