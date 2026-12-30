import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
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
    environment: process.env,
    engine: async ({ rulesByFile }) => {
      const rules = await rulesByFile();
      enabled.push(...Object.keys(rules.get(path.join(root, 'src/a.js')) ?? {}));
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

  it.skipIf(findEngine(process.env) === undefined)(
    'leaves out entries that are not objects',
    async () => {
      const enabled = await enabledRules(
        "export const codingStandardsConfig = () => [false, { rules: { 'no-debugger': 'error' } }];\n",
      );

      expect(enabled).toEqual(['no-debugger']);
    },
  );
});
