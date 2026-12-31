import { existsSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { writeFiles } from '../../../../diff/git/test-support/fixture-files.mts';
import {
  projectFiles,
  useMonorepoFixtures,
  violation,
} from '../../test-support/monorepo-harness.mts';
import { policy } from '../../../../diff/execution/test-support/analyzer-findings.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { tracedGit } from '../../test-support/git-trace.mts';

const { repository, run, temporaryRoot } = useMonorepoFixtures();
const DIGEST = /built-in: git diff HEAD --no-ext-diff /u;
const SEARCH_AHEAD = /built-in: git ls-files -z --cached$/u;
const PROJECT_QUESTIONS =
  /built-in: git (?:rev-parse (?:--show-toplevel|(?:--verify \S+ )?'?\S+\^\{commit\}'?)|merge-base \S+ \S+)$/u;
const HEAD_WORKTREE = /built-in: git worktree add --detach \S+\/head [0-9a-f]{40}$/u;

function emptyCache(): Record<string, string> {
  return { XDG_CACHE_HOME: temporaryRoot('nitpicker-shared-head-cache-') };
}

afterEach(() => {
  vi.unstubAllEnvs();
});

function services(): string {
  return repository({
    'nitpicker.config.json': JSON.stringify({ projects: ['web', 'admin'] }),
    ...projectFiles('web', {
      'package.json': '{"name":"web","version":"1.0.0"}\n',
      'src/a.ts': 'export const a = 1;\n',
    }),
    ...projectFiles('admin', {
      'package.json': '{"name":"admin","version":"1.0.0"}\n',
      'src/b.ts': 'export const b = 1;\n',
    }),
  });
}

function traced(): () => string[] {
  return tracedGit(temporaryRoot, HEAD_WORKTREE);
}

describe('one head worktree for the projects of a monorepo run', () => {
  it('checks out the head once for --all and finds what a run of each project alone finds', async () => {
    const root = services();
    writeFiles(root, { 'web/src/a.ts': violation('web-finding') });
    const alone = await run(root, ['--all', '--project', 'web'], { withoutBase: true });
    const headWorktrees = traced();

    const shared = await run(root, ['--all', '--jobs', '1'], {
      withoutBase: true,
      environment: emptyCache(),
    });

    expect(headWorktrees()).toHaveLength(1);
    expect(shared.json('web/findings.json')).toEqual(alone.json('web/findings.json'));
  });
  it('checks out the head once when a change touches several projects', async () => {
    const root = services();
    writeFiles(root, {
      'web/src/a.ts': violation('web-finding'),
      'admin/src/b.ts': 'export const b = 2;\n',
    });
    const alone = await run(root, ['--project', 'web']);
    const headWorktrees = traced();

    const shared = await run(root, ['--jobs', '1'], { environment: emptyCache() });

    expect(headWorktrees()).toHaveLength(1);
    expect(shared.exitCode).toBe(1);
    expect(shared.json('web/new-findings.json')).toEqual(alone.json('web/new-findings.json'));
  });

  it.each([
    ['--all', ['--all', '--jobs', '1'], { withoutBase: true } as const],
    ['comparison', ['--jobs', '1'], {}],
  ])(
    'digests the working tree once for the projects of one %s run',
    async (_name, command, base) => {
      const root = services();
      writeFiles(root, {
        'web/src/a.ts': violation('web-finding'),
        'admin/src/b.ts': 'export const b = 2;\n',
      });
      const digests = tracedGit(temporaryRoot, DIGEST);

      const shared = await run(root, command, {
        ...base,
        environment: emptyCache(),
      });

      const [web, admin] = ['web', 'admin'].map((name) =>
        fieldOf(shared.json(`${name}/summary.json`), 'workingTree'),
      );
      expect(web).toMatch(/^[0-9a-f]{64}$/u);
      expect(admin).toBe(web);
      expect(digests()).toHaveLength(1);
    },
  );

  it.each([
    ['--all', { withoutBase: true }],
    ['--quick', {}],
  ] as const)(
    'asks git no more questions about the repository for one project more (%s)',
    async (mode, base) => {
      const root = services();
      writeFiles(root, {
        'nitpicker.config.json': JSON.stringify({ projects: ['web', 'admin', 'shop'] }),
        ...projectFiles('shop', { 'package.json': '{"name":"shop","version":"1.0.0"}\n' }),
      });
      const questions = tracedGit(temporaryRoot, PROJECT_QUESTIONS);
      function runOf(projects: readonly string[]): ReturnType<typeof run> {
        const named = projects.flatMap((project) => ['--project', project]);
        const options = { ...base, environment: emptyCache() };
        return run(root, [mode, '--jobs', '1', ...named], options);
      }

      const shared = await runOf(['web', 'admin']);
      const forTwo = questions().length;
      await runOf(['web', 'admin', 'shop']);

      expect(forTwo).toBeGreaterThan(0);
      expect(questions()).toHaveLength(2 * forTwo);
      expect(fieldOf(shared.json('web/summary.json'), 'projectPath')).toBe('web');
      expect(fieldOf(shared.json('admin/summary.json'), 'projectPath')).toBe('admin');
    },
  );

  it('searches ahead of the listing for a run of one project only', async () => {
    const root = services();
    const alone = repository({
      'package.json': '{"name":"alone","version":"1.0.0"}\n',
      'src/a.ts': 'export const a = 1;\n',
      'quality-policy.json': policy(),
    });
    const searches = tracedGit(temporaryRoot, SEARCH_AHEAD);
    const options = { withoutBase: true, environment: emptyCache() } as const;

    await run(root, ['--all', '--jobs', '1'], options);
    expect(searches()).toHaveLength(0);

    await run(alone, ['--all'], options);
    expect(searches()).toHaveLength(1);

    await run(path.join(root, 'web'), ['--all'], { ...options, command: ['--all'] });
    expect(searches()).toHaveLength(2);
  });

  it('leaves the digest to projects that each capture their own head', async () => {
    const root = services();
    writeFiles(root, {
      'nitpicker.config.json': JSON.stringify({ projects: ['web', 'web/inner'] }),
      ...projectFiles('web/inner', { 'package.json': '{"name":"inner","version":"1.0.0"}\n' }),
    });
    const digests = tracedGit(temporaryRoot, DIGEST);

    await run(root, ['--all', '--jobs', '1'], { withoutBase: true, environment: emptyCache() });

    expect(digests()).toHaveLength(2);
  });

  it('captures the same head again when the reports of the last run are still there', async () => {
    const root = services();
    writeFiles(root, { 'web/src/a.ts': violation('web-finding') });
    const headWorktrees = traced();
    const command = ['--all', '--jobs', '1'];

    await run(root, [], { command, environment: emptyCache() });
    await run(root, [], { command, environment: emptyCache() });

    expect(existsSync(path.join(root, 'reports/quality/snapshot/web/findings.json'))).toBe(true);
    const heads = headWorktrees().map((line) => line.slice(line.lastIndexOf(' ')));
    expect(heads).toHaveLength(2);
    expect(new Set(heads).size).toBe(1);
  });
});
