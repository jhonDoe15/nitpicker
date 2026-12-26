import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { collectEngineNotices } from '../../../../../shared/engine/notices/notice-scope.mts';
import { HEAD_POLICY_ENV } from '../../../../../shared/head-policy.mts';
import {
  configuredCompiler,
  nativeCompilerPath,
} from '../../../adapters/typed-engine/compiler-binary.mts';
import { defaultResolvedLayout } from '../../../preset/layout.mts';
import { useTemporaryProjects } from '../../../preset/test-support/temporary-projects.mts';
import { withProject } from './project-model.mts';
import { lintRule } from './lint-rule.mts';

const { projectWith } = useTemporaryProjects('nitpicker-lint-rule-');
const FILE = 'src/a.ts';
const TEXT = 'export const run = (a: number): number => run(a);\n';

function linted(typesFor?: typeof defaultResolvedLayout) {
  const projectRoot = projectWith({
    [FILE]: TEXT,
    'tsconfig.json': '{ "include": ["src"] }',
  });
  const context = {
    projectRoot,
    files: [{ path: FILE }],
    read: (name: string) => (name === FILE ? TEXT : undefined),
    accepts: () => true,
  };
  const { value, notices } = collectEngineNotices(() =>
    withProject(context, (project) =>
      lintRule(project, [FILE], { ruleId: 'no-self-recursion', typesFor }),
    ),
  );
  return { found: value.get(FILE)?.length, notes: notices.map(({ step }) => step) };
}

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('one rule on the files of a project', () => {
  it('reports what the engine finds', () => {
    expect(linted()).toEqual({ found: 1, notes: [] });
  });

  it('asks without types when there is no compiler', () => {
    const policy = '{ "tools": { "typescript": { "compiler": "tsrs" } } }';
    vi.stubEnv(HEAD_POLICY_ENV, path.join(projectWith({ 'policy.json': policy }), 'policy.json'));
    vi.stubEnv('TSRS_BINARY', path.join(import.meta.dirname, 'missing'));

    expect(nativeCompilerPath({ compiler: 'tsrs', environment: process.env })).toBeUndefined();
    expect(configuredCompiler(process.env)).toBe('tsrs');
    expect(linted(defaultResolvedLayout)).toEqual({ found: 1, notes: [] });
  });

  it.each([
    ['is not installed', 'off'],
    ['fails', process.execPath],
  ])('notes that it could not check when the engine %s', (_case, engine) => {
    vi.stubEnv('NITPICKER_ENGINE', engine);

    expect(linted()).toEqual({ found: 0, notes: ['typescript-fix'] });
  });
});
