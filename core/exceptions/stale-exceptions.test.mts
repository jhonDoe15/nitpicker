import { describe, expect, it } from 'vitest';
import { nestedCheckout, useGitCheckouts } from '../diff/git/test-support/git-checkout.mts';
import { useGitFixtures } from '../diff/git/test-support/git-repository.mts';
import { renderClosingSections, staleExceptionLines } from './stale-exceptions.mts';

const { createGitRepository } = useGitFixtures();
const { gitCheckout } = useGitCheckouts();

function repository(files: string[]) {
  return createGitRepository(Object.fromEntries(files.map((file) => [file, '']))).root;
}

const entry = (rule: string, paths: string[]) => ({ rule, paths, reason: 'A reviewed reason.' });

describe('staleExceptionLines', () => {
  it('names each exception whose paths match no file of the project', () => {
    const root = repository(['src/main/a.ts', 'src/main/[id]/b.ts']);
    const config = {
      exceptions: [
        entry('duplicate-clone', ['src/main/**']),
        entry('duplicate-clone', ['src/gone/**', 'lib/*.ts']),
        entry('duplicate-clone', ['src/main/\\[id\\]/b.ts']),
      ],
    };

    expect(staleExceptionLines(config, root)).toEqual([
      'exceptions[1] (duplicate-clone) matches no file: src/gone/**, lib/*.ts',
    ]);
  });

  it('checks the ruff and type-checker exceptions of a Python project too', () => {
    const root = repository(['src/app.py']);
    const config = {
      preset: 'python',
      exceptions: [entry('file-lines-limit', ['gone/**']), entry('file-lines-limit', ['src/*.py'])],
      python: { exceptions: [entry('T201', ['scripts/**']), entry('T201', ['src/*.py'])] },
    };

    expect(staleExceptionLines(config, root)).toEqual([
      'exceptions[0] (file-lines-limit) matches no file: gone/**',
      'python.exceptions[0] (T201) matches no file: scripts/**',
    ]);
  });

  it('leaves the stability exceptions of a Java project alone, whose paths are packages', () => {
    const root = repository(['src/main/java/app/A.java']);
    const config = { preset: 'java', exceptions: [entry('stability-direction', ['app'])] };

    expect(staleExceptionLines(config, root)).toEqual([]);
  });

  it('lets a rule about a folder name the folder itself', () => {
    const root = repository(['src/big/a.ts', 'src/big/b.ts', 'svc/build/out.js', 'src/x.ts']);
    const config = {
      exceptions: [
        entry('folder-files-limit', ['src/big']),
        entry('folder-files-limit', ['src/big/']),
        entry('folder-files-limit', ['src/gone']),
        entry('committed-build-output', ['svc/build']),
        entry('committed-build-output', ['svc/build/**']),
        entry('file-lines-limit', ['src/big']),
      ],
    };

    expect(staleExceptionLines(config, root)).toEqual([
      'exceptions[2] (folder-files-limit) matches no file: src/gone',
      'exceptions[5] (file-lines-limit) matches no file: src/big',
    ]);
  });

  it('lets a stability-direction entry name a feature folder or a package file', () => {
    const root = repository([
      'src/app/features/fines/__init__.py',
      'src/app/features/fines/adapters/store.py',
      'src/app/shared/__init__.py',
    ]);
    const config = {
      preset: 'python',
      exceptions: [
        entry('stability-direction', ['src/app/features/fines']),
        entry('stability-direction', ['src/app/shared/__init__.py']),
        entry('stability-direction', ['app.shared']),
      ],
    };

    expect(staleExceptionLines(config, root)).toEqual([
      'exceptions[2] (stability-direction) matches no file: app.shared',
    ]);
  });

  it('has nothing to say without exceptions', () => {
    expect(staleExceptionLines({}, repository(['a.ts']))).toEqual([]);
  });

  it('does not count ignored folders, nested checkouts or deleted files as matches', () => {
    const root = gitCheckout(
      { 'src/a.ts': '', 'scratch/b.ts': '', ...nestedCheckout('agent', { 'c.ts': '' }) },
      ['scratch/'],
    );
    const config = {
      exceptions: [
        entry('duplicate-clone', ['scratch/**']),
        entry('duplicate-clone', ['agent/**']),
        entry('duplicate-clone', ['src/**']),
      ],
    };

    expect(staleExceptionLines(config, root)).toEqual([
      'exceptions[0] (duplicate-clone) matches no file: scratch/**',
      'exceptions[1] (duplicate-clone) matches no file: agent/**',
    ]);
  });
});

describe('renderClosingSections', () => {
  const report = {
    summary: {},
    newFindings: [],
    resolvedFindings: [],
    unchangedFindings: [],
    changedMetrics: [],
    toolErrors: [],
  };
  const rendered = (root: string, paths: string[]) =>
    renderClosingSections(
      {
        options: { ruleFilters: [] },
        config: { exceptions: paths.map((glob) => entry('duplicate-clone', [glob])) },
        currentProjectRoot: root,
      },
      report,
    );

  it('words the note for one stale exception or several', () => {
    const root = repository(['src/a.ts']);

    expect(rendered(root, ['gone/**'])).toBe(
      'Note: 1 exception matching no file (not failing; remove or fix it):\n' +
        '  exceptions[0] (duplicate-clone) matches no file: gone/**\n',
    );
    expect(rendered(root, ['gone/**', 'lost/**'])).toBe(
      'Note: 2 exceptions matching no file (not failing; remove or fix them):\n' +
        '  exceptions[0] (duplicate-clone) matches no file: gone/**\n' +
        '  exceptions[1] (duplicate-clone) matches no file: lost/**\n',
    );
    expect(rendered(root, [])).toBe('');
  });
});
