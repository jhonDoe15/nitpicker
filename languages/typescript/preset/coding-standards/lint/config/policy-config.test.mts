import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import { fieldOf, fieldsOf } from '../../../../../../shared/values/readers.mts';
import { lintPolicy } from '../policy-lint.mts';

const tree = scratchTrees('nitpicker-policy-config-');
const CONFIG = 'languages/typescript/preset/eslint-config/policies/coding-standards.config.mjs';

async function enabledRules(config: string): Promise<string[]> {
  const enabled: string[] = [];
  const root = tree({ 'src/a.js': 'debugger;\n' });
  await lintPolicy({
    root,
    policyRoot: tree({ [CONFIG]: config }),
    files: [path.join(root, 'src/a.js')],
    environment: {},
    engine: async ({ eslint, files }) => {
      const settings: unknown = await eslint.calculateConfigForFile(files[0] ?? '');
      enabled.push(...Object.keys(fieldsOf(fieldOf(settings, 'rules'))));
      return { results: [], unparsed: [] };
    },
  });
  return enabled;
}

describe('the policy configuration of coding-standards', () => {
  it('is refused when it exports no builder', async () => {
    await expect(enabledRules('export const other = 1;\n')).rejects.toThrow(
      new TypeError('The coding standards configuration exports no codingStandardsConfig'),
    );
  });

  it('leaves out entries that are not objects', async () => {
    const enabled = await enabledRules(
      "export const codingStandardsConfig = () => [false, { rules: { 'no-debugger': 'error' } }];\n",
    );

    expect(enabled).toEqual(['no-debugger']);
  });
});
