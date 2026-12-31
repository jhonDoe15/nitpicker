import { afterEach, describe, expect, it, vi } from 'vitest';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { projectFiles, useMonorepoFixtures } from '../../test-support/monorepo-harness.mts';
import { tracedGit } from '../../test-support/git-trace.mts';

const { repository, run, temporaryRoot } = useMonorepoFixtures();
const PROJECT_QUESTIONS =
  /built-in: git (?:rev-parse (?:--show-toplevel|(?:--verify \S+ )?'?\S+\^\{commit\}'?)|merge-base \S+ \S+)$/u;

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('the compared commits of a monorepo run', () => {
  it('are resolved once, however many projects are compared', async () => {
    const root = repository({
      'nitpicker.config.json': JSON.stringify({ projects: ['web', 'admin', 'shop'] }),
      ...projectFiles('web', { 'src/a.ts': 'export const a = 1;\n' }),
      ...projectFiles('admin', { 'src/b.ts': 'export const b = 1;\n' }),
      ...projectFiles('shop', { 'src/c.ts': 'export const c = 1;\n' }),
    });
    const questions = tracedGit(temporaryRoot, PROJECT_QUESTIONS);
    const cache = () => temporaryRoot('nitpicker-shared-commits-cache-');
    function runOf(projects: readonly string[]): ReturnType<typeof run> {
      const named = projects.flatMap((project) => ['--project', project]);
      const options = { environment: { XDG_CACHE_HOME: cache() } };
      return run(root, ['--quick', '--jobs', '1', ...named], options);
    }

    const shared = await runOf(['web', 'admin']);
    const forTwo = questions().length;
    await runOf(['web', 'admin', 'shop']);

    expect(forTwo).toBeGreaterThan(0);
    expect(questions()).toHaveLength(2 * forTwo);
    expect(fieldOf(shared.json('web/summary.json'), 'projectPath')).toBe('web');
    expect(fieldOf(shared.json('admin/summary.json'), 'projectPath')).toBe('admin');
  });
});
