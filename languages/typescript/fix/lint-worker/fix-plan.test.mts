import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { scratchTrees } from '../../../../shared/test-support/scratch-trees.mts';
import { fixPlanner } from './fix-plan.mts';

const scratchTree = scratchTrees('nitpicker-fix-plan-');

const FIX_PLAN_CONFIG = `export default [
  {
    files: ['**/*.js'],
    rules: { 'no-var': 'error', 'no-unused-vars': 'error', 'no-debugger': 'error', 'no-console': 'error' },
  },
];
`;

function fixPlanProject(): string {
  return scratchTree({
    'eslint.config.mjs': FIX_PLAN_CONFIG,
    'a.js': 'export const a = 1;\n',
    'b.js': 'export const b = 1;\n',
    'notes.txt': 'not linted\n',
  });
}

describe.skipIf(findEngine(process.env) === undefined)('fixPlanner', () => {
  it('keeps rules without fixes and the fixable rules the engine fixes, for every file it lints', async () => {
    const projectRoot = fixPlanProject();
    const plan = fixPlanner({
      projectRoot,
      configPath: path.join(projectRoot, 'eslint.config.mjs'),
      environment: process.env,
      inJavaScript: (ruleId) => ruleId !== 'no-console',
    });

    const planned = await plan(['a.js', 'b.js', 'notes.txt']);

    expect(planned.groups.map((group) => [group.files, Object.keys(group.rules).sort()])).toEqual([
      [
        ['a.js', 'b.js'],
        ['no-console', 'no-debugger'],
      ],
    ]);
    expect(planned.nativeRules).toEqual([]);
  });

  it('tells rules that fix code from rules that only suggest', async () => {
    const projectRoot = fixPlanProject();
    const plan = fixPlanner({
      projectRoot,
      configPath: path.join(projectRoot, 'eslint.config.mjs'),
      environment: process.env,
      inJavaScript: (_ruleId, offer) => offer === 'code',
    });

    const planned = await plan(['a.js']);

    expect(planned.groups.map((group) => Object.keys(group.rules).sort())).toEqual([
      ['no-console', 'no-debugger', 'no-unused-vars'],
    ]);
  });
});
