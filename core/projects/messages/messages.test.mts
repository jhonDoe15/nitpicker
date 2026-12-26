import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import type { MonorepoPlan, WorkspaceMember } from '../project-types.mts';
import {
  derivedLayoutHint,
  oneProjectCommandMessage,
  rejectPathScope,
  submoduleHint,
  uncheckedHint,
  undeclaredHint,
  unlistedHint,
  writeUndeclaredProjects,
} from './messages.mts';

const scratch = mkdtempSync(path.join(tmpdir(), 'nitpicker-messages-'));

afterAll(() => {
  rmSync(scratch, { recursive: true, force: true });
});

function entries(count: number): WorkspaceMember[] {
  return Array.from({ length: count }, (_, index) => ({
    path: `svc/p${String(index + 1)}`,
    origin: index % 2 === 0 ? 'Gradle build' : 'Python project',
  }));
}

describe('undeclaredHint', () => {
  it('is empty when there are no undeclared projects', () => {
    expect(undeclaredHint([])).toEqual([]);
  });

  it('describes one to three projects inline without a list file note', () => {
    expect(undeclaredHint([{ path: 'android', origin: 'Gradle build' }])).toEqual([
      'android (Gradle build) looks like a project of its own, and this run does not gate it ' +
        'with its own preset. To gate it in one run, list it in "projects" of ' +
        'nitpicker.config.json, for example "projects": [".", "android"].',
    ]);
    expect(
      undeclaredHint(entries(3), ['.'], { listFile: 'reports/undeclared-projects.txt' }),
    ).toEqual([
      'svc/p1 (Gradle build), svc/p2 (Python project), svc/p3 (Gradle build) look like projects ' +
        'of their own, and this run does not gate them with their own preset. To gate each in ' +
        'one run, list them in "projects" of nitpicker.config.json, for example ' +
        '"projects": [".", "svc/p1", "svc/p2", "svc/p3"].',
    ]);
  });

  it('shortens four or more projects to the total count, first three paths, and optional list file', () => {
    const many = entries(12);

    expect(
      undeclaredHint(many, ['.'], { listFile: 'reports/quality/diff/undeclared-projects.txt' }),
    ).toEqual([
      '12 folders look like projects of their own: svc/p1 (Gradle build), ' +
        'svc/p2 (Python project), svc/p3 (Gradle build), and 9 more. This run does not gate ' +
        'them with their own preset. To gate each in one run, list them in "projects" of ' +
        'nitpicker.config.json, for example "projects": [".", "svc/p1", "svc/p2", "svc/p3", ...]. ' +
        'Full list: reports/quality/diff/undeclared-projects.txt.',
    ]);
    expect(undeclaredHint(many, ['web', 'api'])).toEqual([
      '12 folders look like projects of their own: svc/p1 (Gradle build), ' +
        'svc/p2 (Python project), svc/p3 (Gradle build), and 9 more. This run does not gate ' +
        'them with their own preset. To gate each in one run, list them in "projects" of ' +
        'nitpicker.config.json, for example "projects": ["web", "api", "svc/p1", "svc/p2", "svc/p3", ...].',
    ]);
  });

  it('keeps the projects example short even when current has many projects', () => {
    const [notice] = undeclaredHint(entries(5), ['a', 'b', 'c', 'd', 'e']);

    expect(notice).toBe(
      '5 folders look like projects of their own: svc/p1 (Gradle build), ' +
        'svc/p2 (Python project), svc/p3 (Gradle build), and 2 more. This run does not gate ' +
        'them with their own preset. To gate each in one run, list them in "projects" of ' +
        'nitpicker.config.json, for example ' +
        '"projects": ["a", "b", "c", ..., "svc/p1", "svc/p2", "svc/p3", ...].',
    );
  });
});

describe('writeUndeclaredProjects', () => {
  it('writes all entries one per line when more than three are found and removes stale files later', () => {
    const repoRoot = mkdtempSync(path.join(scratch, 'repo-'));
    const outputRoot = path.join(repoRoot, 'reports', 'quality', 'diff');
    const file = path.join(outputRoot, 'undeclared-projects.txt');

    expect(writeUndeclaredProjects(outputRoot, entries(3), repoRoot)).toBeUndefined();
    expect(existsSync(file)).toBe(false);

    expect(writeUndeclaredProjects(outputRoot, entries(5), repoRoot)).toBe(
      'reports/quality/diff/undeclared-projects.txt',
    );
    expect(readFileSync(file, 'utf8')).toBe(
      [
        'svc/p1 (Gradle build)',
        'svc/p2 (Python project)',
        'svc/p3 (Gradle build)',
        'svc/p4 (Python project)',
        'svc/p5 (Gradle build)',
        '',
      ].join('\n'),
    );

    expect(writeUndeclaredProjects(outputRoot, entries(2), repoRoot)).toBeUndefined();
    expect(existsSync(file)).toBe(false);
  });

  it('returns the full file path when outputRoot is outside baseRoot or baseRoot is omitted', () => {
    const repoRoot = mkdtempSync(path.join(scratch, 'repo-'));
    const outputRoot = mkdtempSync(path.join(scratch, 'external-'));
    const expected = path.join(outputRoot, 'undeclared-projects.txt');

    expect(writeUndeclaredProjects(outputRoot, entries(4))).toBe(expected);
    expect(writeUndeclaredProjects(outputRoot, entries(4), repoRoot)).toBe(expected);
  });
});

describe('derivedLayoutHint', () => {
  it('names the projects whose source roots were derived', () => {
    expect(
      derivedLayoutHint([
        { path: 'packages/app', derivedSourceRoots: ['.'] },
        { path: 'packages/lib' },
      ]),
    ).toEqual([
      'No src folder in packages/app (["."]), so their source roots come from tsconfig.json, ' +
        'package.json or the package root. Set "layout.sourceRoots" in each project config to pin them.',
    ]);
  });

  it('says nothing when every project has its source roots', () => {
    expect(derivedLayoutHint([{ path: 'packages/lib' }])).toEqual([]);
  });
});

const ROOT_ONLY: MonorepoPlan = {
  root: '/repo',
  repositoryRoot: '/repo',
  prefix: '.',
  rootConfig: {},
  source: 'declared',
  projects: [
    {
      path: '.',
      folder: '.',
      absolute: '/repo',
      repoPath: '.',
      overlay: undefined,
      preset: 'typescript',
      sharedFiles: [],
    },
  ],
  undeclared: [],
};

const SCOPE =
  'Paths narrow one project, and these paths belong to the top folder of a monorepo of ' +
  '1 projects (.). Choose projects with --project <path>, or give paths in a project folder ' +
  'that has its own package.json or nitpicker.config.json.';

describe('commands and paths at the top of a monorepo', () => {
  it('uses a placeholder folder when the root is the only project', () => {
    expect(oneProjectCommandMessage(ROOT_ONLY, 'fix')).toBe(
      'nitpicker: "fix" works on one project, and /repo is a monorepo of 1 projects (.). ' +
        'Run it in a project folder (cd <project> && nitpicker fix ...), or set "projects": [] ' +
        'in the root nitpicker.config.json to gate the repository as one project.\n',
    );
  });

  it('refuses a scope or paths, and hints at quoting only next to --project', () => {
    expect(() => {
      rejectPathScope(ROOT_ONLY, {}, undefined);
    }).toThrow(new Error(SCOPE));
    expect(() => {
      rejectPathScope(ROOT_ONLY, undefined, { paths: ['a.ts'], projectPaths: ['web'] });
    }).toThrow(
      new Error(
        `${SCOPE} If the shell expanded a --project glob into these paths, quote it: ` +
          "--project 'packages/*'.",
      ),
    );
    expect(() => {
      rejectPathScope(ROOT_ONLY, undefined, { paths: [] });
    }).not.toThrow();
    expect(() => {
      rejectPathScope(ROOT_ONLY, undefined, undefined);
    }).not.toThrow();
  });
});

describe('folders a run does not check', () => {
  it('words one and several submodules and unlisted folders', () => {
    expect([unlistedHint([]), submoduleHint([]), submoduleHint(['a'])]).toEqual([
      [],
      [],
      [
        'a is a Git submodule, which this run does not check: run nitpicker inside it to gate ' +
          'its own changes.',
      ],
    ]);
    expect(submoduleHint(['a', 'b'])).toEqual([
      'a, b are Git submodules, which this run does not check: run nitpicker inside each to ' +
        'gate their own changes.',
    ]);
    expect(unlistedHint(['a'])).toEqual([
      'a now holds a project file but is not in "projects" of nitpicker.config.json, so no ' +
        'project gates it. Add it to "projects" to gate it.',
    ]);
  });
});

describe('uncheckedHint', () => {
  it('names the folders no project builds, and says nothing without any', () => {
    expect([uncheckedHint([]), uncheckedHint(['lib', 'svc/inner'])]).toEqual([
      [],
      [
        'Java or Kotlin code in lib, svc/inner is not checked: no project of this run builds it. ' +
          'List the folders of the Gradle builds that compile it in "projects" of nitpicker.config.json.',
      ],
    ]);
  });
});
