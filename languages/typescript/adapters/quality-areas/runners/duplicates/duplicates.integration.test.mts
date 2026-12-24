import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import { PACKAGE_ROOT } from '../../../../../../core/tooling/tool-resolution.mts';
import { testOptions } from '../../../test-runners/typed/test-options.mts';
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
  it('are found in a named folder, which is what the project folder is compared with', () => {
    expect(copiedUnder('lib', 'lib/web.ts', 'lib/mail.ts')).toEqual(['duplicate-clone']);
  });

  it('are found next to package.json', () => {
    expect(copiedUnder('.', 'web.ts', 'mail.ts')).toEqual(['duplicate-clone']);
  });

  it('are found in its folders', () => {
    expect(copiedUnder('.', 'lib/web.ts', 'jobs/mail.ts')).toEqual(['duplicate-clone']);
  });

  it('are not looked for in a hidden folder, which holds tool output', () => {
    expect(copiedUnder('.', 'web.ts', '.cache/web.ts')).toEqual([]);
  });

  it('are not looked for in a hidden folder further down', () => {
    expect(copiedUnder('.', 'lib/web.ts', 'lib/.cache/web.ts')).toEqual([]);
  });

  it('are not looked for in installed packages', () => {
    expect(copiedUnder('.', 'web.ts', 'node_modules/web/index.ts')).toEqual([]);
  });
});

describe('the duplicates of a project', () => {
  it('are not looked for without a source folder', () => {
    expect(findings({ 'package.json': '{}' })).toEqual([]);
  });

  it('are none, with no renamed copy either, where a source folder holds no code', () => {
    expect(findings({ 'src/notes.md': 'text\n' })).toEqual([]);
  });
});
