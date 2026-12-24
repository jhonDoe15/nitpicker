import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import * as typescriptParser from '@typescript-eslint/parser';
import { Linter } from 'eslint';
import { describe, expect, it } from 'vitest';
import { useProjects } from '../../../../../core/init/test-support/projects.mts';
import CASES from '../../../../../shared/library-behaviours/fixtures/rule-cases.json' with { type: 'json' };
import { escapeRegExp } from '../../../../../shared/paths/glob.mts';
import { rule as sharedMock } from '../../eslint-plugin/test-quality/shared-mocks/no-uncleared-shared-mock.mts';
import { rule as clientTimeout } from '../../eslint-plugin/rules/clients/require-client-timeout.mts';
import { ruleModule } from '../../eslint-plugin/test-support/rule-tester.mts';

const RULES = {
  'no-uncleared-shared-mock': ruleModule(sharedMock),
  'require-client-timeout': ruleModule(clientTimeout),
};
const project = useProjects();

describe('a rule that depends on the version of a library', () => {
  it.each(CASES)(
    '$rule: $name',
    ({ rule, restoresAll, source = 'src/a.test.ts', files, code, reports }) => {
      const root = project(
        Object.fromEntries(
          Object.entries(files)
            .filter(([, content]) => content !== undefined)
            .map(([file, content]) => [file, JSON.stringify(content)]),
        ),
      );
      const filename = path.join(root, source);
      mkdirSync(path.dirname(filename), { recursive: true });
      writeFileSync(filename, code.join('\n'));

      const messages = new Linter({ cwd: root }).verify(
        code.join('\n'),
        [
          {
            files: ['**/*.{ts,tsx}'],
            languageOptions: { parser: typescriptParser },
            plugins: { nitpicker: { rules: RULES } },
            rules: {
              [`nitpicker/${rule}`]: restoresAll === true ? ['error', { restoresAll }] : 'error',
            },
          },
        ],
        { filename },
      );
      expect(messages.map(({ message }) => message)).toEqual(
        reports.map((start) => expect.stringMatching(new RegExp(`^${escapeRegExp(start)}`, 'u'))),
      );
    },
  );
});
