import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { HEAD_POLICY_ENV } from '../../../../../shared/head-policy.mts';
import {
  parseArguments,
  POLICY_ROOT_OPTION,
  PROJECT_ROOT_OPTION,
} from '../../../../../languages/typescript/adapters/static-checks/arguments.mts';
import { runPrettier } from '../../../../../languages/typescript/adapters/static-checks/prettier.mts';
import { toolRoot, useStaticCheckFixtures } from './test-support/static-check-fixtures.mts';
import { writeFiles } from '../../../git/test-support/fixture-files.mts';

const { generatedSnapshot } = useStaticCheckFixtures();

afterEach(() => {
  vi.unstubAllEnvs();
});

function runPrettierOn(projectRoot: string) {
  return runPrettier({
    ...parseArguments([
      '--analyzer-name',
      'prettier-format',
      '--kind',
      'prettier',
      PROJECT_ROOT_OPTION,
      projectRoot,
      '--live-project-root',
      projectRoot,
      POLICY_ROOT_OPTION,
      toolRoot,
      '--config',
      'languages/typescript/preset/defaults/.prettierrc.json',
      '--ignore-path',
      'languages/typescript/preset/defaults/.prettierignore',
      '--pattern',
      'src/main/**/*.ts',
      '--tool-root',
      toolRoot,
    ]),
    environment: process.env,
  });
}

describe('a project Prettier config that cannot load', () => {
  it.each([
    { precedence: ['nitpicker', 'project'], config: '"no-such-shared-config"\n' },
    { precedence: ['nitpicker', 'project'], config: '{ "\n' },
    { precedence: ['project'], config: '"no-such-shared-config"\n' },
    { precedence: ['nitpicker', 'project'], config: '{"plugins":["no-such-plugin"]}\n' },
    { precedence: ['project'], config: '{"plugins":["./no-such-plugin.mjs"]}\n' },
    {
      precedence: ['project'],
      config: '{"overrides":[{"files":"*.ts","options":{"plugins":["no-such-plugin"]}}]}\n',
    },
  ])(
    'is noted and the files are still checked, with precedence $precedence and $config',
    async ({ precedence, config }) => {
      const projectRoot = generatedSnapshot();
      const policyFile = path.join(projectRoot, '..', 'policy.json');
      writeFileSync(policyFile, JSON.stringify({ tools: { prettier: { precedence } } }));
      vi.stubEnv(HEAD_POLICY_ENV, policyFile);
      writeFiles(projectRoot, {
        '.prettierrc': config,
        'src/main/loose.ts': 'export const a={value:1}\n',
      });

      const findings = await runPrettierOn(projectRoot);

      expect(findings.map(({ path: file, rule }) => ({ file, rule }))).toEqual([
        { file: '.', rule: 'prettier/config-not-loaded' },
        { file: 'src/main/loose.ts', rule: 'prettier/prettier' },
      ]);
    },
  );
});
