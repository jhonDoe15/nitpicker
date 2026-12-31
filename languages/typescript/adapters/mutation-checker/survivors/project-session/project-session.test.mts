import { readFileSync } from 'node:fs';
import path from 'node:path';
import { expect, it } from 'vitest';
import { strictProjects } from '../../test-support/strict-project.mts';
import { openProjectSurvivorChecker } from '../project-session.mts';

const projects = strictProjects('project-session-');

it.each([false, true])('isolates mutations from existing diagnostics (%s)', async (legacy) => {
  const source = legacy ? "export const n: number = 'old';\n" : 'export const n: number = 1;\n';
  const root = projects.create(source, { skipLibCheck: true }, {});
  const file = path.join(root, 'src/main.ts');
  const checker = openProjectSurvivorChecker(path.join(root, 'tsconfig.json'));
  try {
    expect(checker.baselineErrorCount).toBe(legacy ? 1 : 0);
    expect(await checker.hasCompileError(file, `\n${source}`)).toBe(false);
    expect(
      await checker.hasCompileError(file, `${source}export const extra: number = 'new';\n`),
    ).toBe(true);
    expect(await checker.hasCompileError(file, source)).toBe(false);
    expect(
      await checker.hasCompileError(path.join(root, 'outside.ts'), "const n: number = 'bad';"),
    ).toBe(false);
    expect(readFileSync(file, 'utf8')).toBe(source);
  } finally {
    await checker.close();
  }
});

it('keeps a missing configured source in the baseline without losing valid files', async () => {
  const source = 'export const n: number = 1;\n';
  const root = projects.create(
    source,
    { skipLibCheck: true },
    {
      'tsconfig.json': JSON.stringify({
        compilerOptions: { strict: true, types: [], lib: ['ES2022'] },
        files: ['src/main.ts', 'missing.ts'],
      }),
    },
  );
  const checker = openProjectSurvivorChecker(path.join(root, 'tsconfig.json'));
  try {
    expect(checker.baselineErrorCount).toBe(1);
    expect(await checker.hasCompileError(path.join(root, 'src/main.ts'), source)).toBe(false);
    expect(
      await checker.hasCompileError(
        path.join(root, 'src/main.ts'),
        "export const n: number = 'bad';",
      ),
    ).toBe(true);
  } finally {
    await checker.close();
  }
});
