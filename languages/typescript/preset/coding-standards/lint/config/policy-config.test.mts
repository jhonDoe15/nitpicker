import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import { readHeadPolicy } from '../../../../adapters/typed/head-policy.mts';
import { lintPolicy } from '../policy-lint.mts';

const tree = scratchTrees('nitpicker-policy-config-');
const CONFIG = 'languages/typescript/preset/eslint-config/policies/coding-standards.config.mjs';

function headPolicy() {
  const policy = readHeadPolicy();
  return { ...policy, tools: { ...policy.tools, eslint: { engine: 'eslint' } } };
}

function lintWith(config: string) {
  const root = tree({ 'src/a.js': 'debugger;\n' });
  return lintPolicy({
    root,
    policyRoot: tree({ [CONFIG]: config }),
    files: [path.join(root, 'src/a.js')],
    environment: {},
    routes: { engine: () => Promise.resolve(undefined), headPolicy },
  });
}

describe('the policy configuration of coding-standards', () => {
  it('is refused when it exports no builder', async () => {
    await expect(lintWith('export const other = 1;\n')).rejects.toThrow(
      new TypeError('The coding standards configuration exports no codingStandardsConfig'),
    );
  });

  it('leaves out entries that are not objects', async () => {
    const results = await lintWith(
      "export const codingStandardsConfig = () => [false, { rules: { 'no-debugger': 'error' } }];\n",
    );

    expect(results.flatMap(({ messages }) => messages.map(({ ruleId }) => ruleId))).toEqual([
      'no-debugger',
    ]);
  });
});
