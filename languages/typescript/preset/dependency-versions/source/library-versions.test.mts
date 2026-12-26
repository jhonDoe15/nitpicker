import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import * as typescriptParser from '@typescript-eslint/parser';
import { Linter } from 'eslint';
import { describe, expect, it } from 'vitest';
import { useProjects } from '../../../../../core/init/test-support/projects.mts';
import CASES from '../../../../../shared/library-behaviours/fixtures/rule-cases.json' with { type: 'json' };
import { askedRule } from '../../eslint-plugin/test-support/engine-cases/asked/asked-rule.mts';

const sharedMock = askedRule('no-uncleared-shared-mock');
const clientTimeout = askedRule('require-client-timeout');

const RULES = {
  'no-uncleared-shared-mock': sharedMock,
  'require-client-timeout': clientTimeout,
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
      const starts = messages.map(({ message }, index) => message.slice(0, reports[index]?.length));
      expect(starts).toEqual(reports);
    },
  );
});
