import path from 'node:path';
import { ESLint } from 'eslint';
import { afterAll, describe, expect, it } from 'vitest';
import { fieldOf, fieldsOf, listOf } from '../../../../shared/values/readers.mts';
import { wholePolicy } from '../../preset/test-support/policy-part.mts';
import { withHeadCheckoutFacts, resolveHeadPolicy } from '../../preset/head-policy.mts';
import {
  headPolicyFor,
  lintLayered,
  PROJECT_FILES,
  SOURCES,
  temporaryProjects,
} from './test-support/layered-project.mts';
import { layeredPolicy, PROJECT_LAYER_VARIABLE } from './project-layer.mts';

const projects = temporaryProjects();
const PROJECT = ['project', 'nitpicker'];

const NITPICKER_RULES = [
  'src/console.ts nitpicker/no-foo',
  'src/loose.ts directive',
  'src/params.ts max-params',
  'src/strict/locked.ts directive',
];

function rulesOf(findings: readonly { file: string; ruleId: unknown }[]) {
  return [...new Set(findings.map(({ file, ruleId }) => `${file} ${String(ruleId)}`))].toSorted();
}

afterAll(() => {
  projects.remove();
});

describe.each(['eslint', 'oxlint'])('the ESLint project config on %s', (engine) => {
  it('applies only its settings for nitpicker rules to the policy checks besides eslint-lint', async () => {
    const root = projects.create({ ...SOURCES, ...PROJECT_FILES });
    const findings = await lintLayered({
      projectRoot: root,
      policy: headPolicyFor({ engine, precedence: PROJECT, liveProjectRoot: root }),
      configRelativePath: 'languages/typescript/preset/eslint-config/policies/errors.config.mjs',
    });

    expect(rulesOf(findings)).toEqual(NITPICKER_RULES);
  });

  it('fails the analyzer for a config ESLint rejects', async () => {
    const root = projects.create({
      ...SOURCES,
      'eslint.config.mjs': "export default [{ rules: { eqeqeq: 'loud' } }];\n",
    });
    const policy = headPolicyFor({ engine, precedence: PROJECT, liveProjectRoot: root });

    await expect(lintLayered({ projectRoot: root, policy })).rejects.toThrow(
      /"eqeqeq".*Expected severity of "off", 0, "warn", 1, "error", or 2\./su,
    );
  });
});

describe('the ESLint project config of a base snapshot', () => {
  it('is read from the head checkout', async () => {
    const head = projects.create({ ...SOURCES, ...PROJECT_FILES });
    const base = projects.create({
      ...SOURCES,
      'eslint.config.mjs': "export default [{ rules: { 'no-debugger': 'error' } }];\n",
      'src/debugger.ts': 'debugger;\n',
    });
    const config = { tools: { eslint: { engine: 'oxlint', precedence: PROJECT } } };
    const headPolicy = headPolicyFor({
      engine: 'oxlint',
      precedence: PROJECT,
      liveProjectRoot: head,
    });
    const basePolicy = withHeadCheckoutFacts(resolveHeadPolicy(config), headPolicy);

    expect(basePolicy.tools?.eslint).toEqual(headPolicy.tools?.eslint);
    expect(
      rulesOf(await lintLayered({ projectRoot: base, liveProjectRoot: head, policy: basePolicy })),
    ).toEqual([...NITPICKER_RULES, 'src/equal.ts eqeqeq', 'src/named.ts house/no-bar'].toSorted());
  });
});

describe('a project config that brings typescript-eslint itself', () => {
  const ADDED_RULE = '@typescript-eslint/class-methods-use-this';

  it.each([PROJECT, PROJECT.toReversed()])(
    'lints beside the shipped policy with %s before %s',
    async (...precedence) => {
      const root = projects.create({
        'eslint.config.mjs': [
          `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};`,
          `export default [...tseslint.configs.strict, { rules: { '${ADDED_RULE}': 'error' } }];`,
        ].join('\n'),
      });
      const layer = {
        config: path.join(root, 'eslint.config.mjs'),
        nitpickerFirst: precedence[0] === 'nitpicker',
        addsRules: true,
      };
      const layered = await layeredPolicy((await wholePolicy()).map(fieldsOf), {
        [PROJECT_LAYER_VARIABLE]: JSON.stringify(layer),
      });
      const eslint = new ESLint({
        cwd: root,
        overrideConfigFile: true,
        overrideConfig: layered,
      });
      const config: unknown = await eslint.calculateConfigForFile('src/main/a.ts');

      expect(listOf(fieldOf(fieldOf(config, 'rules'), ADDED_RULE))[0]).toBe(2);
    },
  );
});
