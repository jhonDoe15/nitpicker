import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { resolveLayoutFor } from '../test-support/fix-test-support.mts';
import { directWriter } from '../../../../core/fix/engine/writer.mts';
import { codeName } from './code-fix-rules.mts';
import { codeFixStep } from './code-fix-step.mts';
import { createFixService } from './language-service.mts';
import { acceptedGroups } from './plan-code-fixes.mts';

const { temporaryRoot } = useGitFixtures();
const SOURCE = 'export function run(): number {\n  const unused = 1;\n  return 1;\n}\n';

describe('codeFixStep', () => {
  it('rewrites the file that changed and leaves the other alone', () => {
    const root = temporaryRoot('nitpicker-code-fix-step-');
    writeFileSync(path.join(root, 'a.ts'), SOURCE);
    writeFileSync(path.join(root, 'b.ts'), 'export const b = 1;\n');
    const step = codeFixStep(
      {
        projectRoot: root,
        layout: resolveLayoutFor(undefined),
        selectedRules: [codeName(6133)],
        writer: directWriter(root),
      },
      [{ path: 'a.ts' }, { path: 'b.ts' }],
    );

    expect(step.fixedFindings).toEqual([
      'a.ts:2 typescript-typecheck/TS6133 (typescript-code-fix)',
    ]);
    expect(readFileSync(path.join(root, 'a.ts'), 'utf8')).toBe(
      'export function run(): number {\n  return 1;\n}\n',
    );
  });
});

describe('createFixService', () => {
  it('reads the newest target only TypeScript 7 knows', () => {
    const root = temporaryRoot('nitpicker-code-fix-target-');
    writeFileSync(path.join(root, 'tsconfig.json'), '{"compilerOptions":{"target":"es2026"}}');

    const fixService = createFixService({ projectRoot: root, javascript: false, names: [] });

    expect(fixService.host.getCompilationSettings().target).toBe(99);
    fixService.dispose();
  });

  it('has no snapshot of a file that does not exist', () => {
    const fixService = createFixService({
      projectRoot: '/nitpicker-no-such-project',
      javascript: false,
      names: [],
    });

    expect(fixService.host.getScriptSnapshot('/nitpicker-no-such-project/a.ts')).toBeUndefined();
    fixService.dispose();
  });
});

describe('acceptedGroups', () => {
  function group(rule: string, start: number, end: number) {
    return { rule, line: 1, edits: [{ start, end, text: '' }] };
  }

  it('takes the groups in order and drops one that touches an earlier one', () => {
    const groups = [group('late', 10, 12), group('clash', 3, 6), group('first', 0, 4)];

    expect(acceptedGroups(groups).map(({ rule }) => rule)).toEqual(['first', 'late']);
  });
});
