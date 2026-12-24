import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  runNitpicker,
  useCleanProjects,
} from '../../../typescript/preset/clean-projects/test-support/clean-project.mts';

const fixtureRoot = path.join(import.meta.dirname, '../fixtures/js-clean');
const FIXTURE_TIMEOUT_MS = 300_000;

describe('--fix on the js-clean fixture project', () => {
  const projects = useCleanProjects(process.env);

  function createProject(files: Record<string, string>) {
    return projects.createProject({ fixtureRoot, name: 'js-clean', files });
  }

  it(
    'fixes the changed .js files with ESLint and Prettier',
    async () => {
      const root = createProject({ 'src/main/changed.js': 'export const changed = 1;\n' });
      writeFileSync(path.join(root, 'src/main/changed.js'), 'export let changed=3;\n');

      const { exitCode, stdoutText } = await runNitpicker(root, [
        '--fix',
        '--base',
        'main',
        '--analyzer',
        'eslint-lint',
        '--analyzer',
        'prettier-format',
        '--output',
        path.join(root, 'reports/fix'),
      ]);

      expect(readFileSync(path.join(root, 'src/main/changed.js'), 'utf8')).toBe(
        'export const changed = 3;\n',
      );
      expect(stdoutText).toBe(
        [
          'Fixed files:',
          'src/main/changed.js',
          'Fix notes:',
          '  eslint --fix rewrote src/main/changed.js',
          '  prettier rewrote src/main/changed.js',
          'Base: main (argument)',
          '',
          'Quality gate summary',
          '✓ No new enforceable violations',
          'Ran only: eslint-lint, prettier-format. Run nitpicker without --analyzer before you finish.',
          `Full diagnostics: ${root}/reports/fix/report.txt`,
          '',
        ].join('\n'),
      );
      expect(exitCode, stdoutText).toBe(0);
    },
    FIXTURE_TIMEOUT_MS,
  );
});
