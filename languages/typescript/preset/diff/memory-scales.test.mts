import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../shared/test-support/scratch-trees.mts';
import { entry } from '../../entry.mts';
import { memoryScaleOf, withOtherCompilerSizes, withSizeScales } from './memory-scales.mts';
import { memoryEstimate } from '../../../../core/diff/execution/preparation/project-size.mts';

const tree = scratchTrees('nitpicker-memory-scales-');

function projectWithTsconfig(config = '{}'): string {
  return tree({ 'tsconfig.json': config });
}

function estimateWith(memoryScale: unknown, files = 0): number {
  return memoryEstimate({ memoryScale }, projectWithTsconfig(), () => files).total;
}

function estimate(name: string, environment: Record<string, string>, config?: string): number {
  return memoryEstimate(
    { name, memoryScale: memoryScaleOf(name, environment) },
    projectWithTsconfig(config),
    () => 0,
  ).total;
}

const SERVED = { NITPICKER_TYPED_SERVER: '/tmp/nitpicker-ts-x/s' };
const TS7_REWRITE = '{ "compilerOptions": { "baseUrl": "." } }';

describe('memory scales', () => {
  it('keeps no room for a program when the typed server holds the one structure reads', () => {
    const otherCompiler = (environment: Record<string, string>): number =>
      estimateWith(memoryScaleOf('structure', environment, 'other'));

    expect(otherCompiler({})).toBe(3150);
    expect(otherCompiler(SERVED)).toBe(300);
    expect(otherCompiler({ NITPICKER_TYPED_SERVER: 'off' })).toBe(3150);
  });

  it('reserves nothing for files the project excludes, whatever compiles the program', () => {
    const root = tree({
      '.git/HEAD': '',
      'src/kept.ts': '',
      ...Object.fromEntries(
        Array.from({ length: 99 }, (_, index) => [`fixtures/f${String(index)}.ts`, '']),
      ),
    });
    const isExcluded = (file: string): boolean => file.startsWith('fixtures/');
    const all = withSizeScales({ name: 'structure' }, {});
    const kept = withSizeScales({ name: 'structure' }, {}, isExcluded);

    expect(memoryEstimate(all, root).ownProcess).toBe(320);
    expect(memoryEstimate(kept, root).ownProcess).toBe(300);
    expect(memoryEstimate(withOtherCompilerSizes(all, {}), root).ownProcess).toBe(370);
    expect(memoryEstimate(withOtherCompilerSizes(kept, {}), root).ownProcess).toBe(301);
  });

  it('leaves an analyzer without a size as it is for another compiler', () => {
    const analyzer = { name: 'unknown-analyzer' };

    expect(withOtherCompilerSizes(analyzer, {})).toBe(analyzer);
  });

  it('counts no program for a type check the shared typed server answers', () => {
    expect(estimate('typescript-typecheck', SERVED)).toBe(300);
    expect(estimate('typescript-typecheck', { NITPICKER_TYPED_SERVER: 'off' })).toBe(900);
  });

  it('reserves sibling files only when the type check builds the program itself', () => {
    const root = tree({
      'app/tsconfig.json': '{"references":[{"path":"../lib"}]}',
      'lib/tsconfig.json': '{}',
    });
    const app = path.join(root, 'app');
    function reservation(environment: Record<string, string>, compiler: 'tsrs' | 'other') {
      const memoryScale = memoryScaleOf('typescript-typecheck', environment, compiler);
      return memoryEstimate({ memoryScale }, app, (folder) => (folder === app ? 500 : 4000));
    }

    expect(reservation(SERVED, 'tsrs')).toEqual({ total: 335, ownProcess: 335 });
    expect(reservation({}, 'tsrs')).toEqual({ total: 1215, ownProcess: 335 });
    expect(reservation(SERVED, 'other')).toEqual({ total: 800, ownProcess: 800 });
    expect(reservation({}, 'other')).toEqual({ total: 6650, ownProcess: 800 });
  });

  it('keeps the type check program when the config must be rewritten for TypeScript 7', () => {
    expect(estimate('typescript-typecheck', SERVED, TS7_REWRITE)).toBe(900);
  });

  it('keeps the type check program when a covering ancestor config must be rewritten', () => {
    const root = tree({
      '.git': '',
      'tsconfig.json': '{ "include": ["app"], "compilerOptions": { "baseUrl": "." } }',
      'app/package.json': '{}',
    });
    expect(
      memoryEstimate(
        {
          name: 'typescript-typecheck',
          memoryScale: memoryScaleOf('typescript-typecheck', SERVED),
        },
        `${root}/app`,
        () => 0,
      ).total,
    ).toBe(900);
  });

  it('keeps the type check program when the tool settings make the check build its own', () => {
    const served = withSizeScales({ name: 'typescript-typecheck' }, SERVED);
    const own = (typescript: Record<string, string>): number =>
      memoryEstimate(
        entry.configureAnalyzer(served, { preset: 'typescript', tools: { typescript } }),
        projectWithTsconfig(),
        () => 0,
      ).total;

    expect(own({ engine: 'project' })).toBe(2150);
    expect(own({ project: 'tsconfig.app.json' })).toBe(2150);
    expect(own({ engine: 'native' })).toBe(300);
  });

  it('sizes a type check in the runner for JavaScript TypeScript when tsrs cannot take the config', () => {
    expect(
      estimate('typescript-typecheck', SERVED, '{ "compilerOptions": { "module": "amd" } }'),
    ).toBe(2150);
  });

  it('keeps the lint program, because tsgolint and the residual ESLint pass build their own', () => {
    expect(estimate('eslint-lint', SERVED)).toBe(1300);
  });

  it('sizes structure by whether tsrs can take the config that covers the project', () => {
    const covered = (compilerOptions: string): number => {
      const root = tree({
        '.git': '',
        'tsconfig.json': `{ "include": ["app"], "compilerOptions": ${compilerOptions} }`,
        'app/package.json': '{}',
      });
      return memoryEstimate({ memoryScale: memoryScaleOf('structure', {}) }, `${root}/app`, () => 0)
        .total;
    };

    expect(covered('{}')).toBe(1200);
    expect(covered('{ "module": "amd" }')).toBe(3150);
  });

  it.each([
    { check: 'typescript-typecheck', files: 4200, peak: 1016 },
    { check: 'typescript-typecheck', files: 2785, peak: 753 },
    { check: 'typescript-typecheck', files: 6431, peak: 1150 },
    { check: 'structure', files: 4200, peak: 1489 },
    { check: 'structure', files: 2785, peak: 1233 },
    { check: 'eslint-lint', files: 2785, peak: 1127 },
    { check: 'eslint-lint', files: 3635, peak: 1501 },
    { check: 'coding-standards', files: 4200, peak: 734 },
    { check: 'eslint-lint', files: 8950, peak: 2717 },
    { check: 'typescript-typecheck', files: 8950, peak: 1312 },
    { check: 'structure', files: 8950, peak: 2715 },
    { check: 'dead-code', files: 9170, peak: 598 },
    { check: 'duplicates', files: 9170, peak: 1350 },
    { check: 'dependency-architecture', files: 8950, peak: 618 },
    { check: 'prettier-format', files: 8950, peak: 443 },
    { check: 'test-runtime', files: 8950, peak: 409 },
    { check: 'coupling', files: 8950, peak: 329 },
  ])('reserves between the measured peak and 2.5 times it: $check, $files files', (measured) => {
    const { check, files, peak } = measured;
    const scale = memoryScaleOf(check, {});
    const megabytes = estimateWith({ ...scale, roots: undefined, inProject: undefined }, files);

    expect(megabytes).toBeGreaterThanOrEqual(peak);
    expect(megabytes).toBeLessThanOrEqual(peak * 2.5);
  });

  it('marks the lint, structure and type check programs as held by processes their runners start', () => {
    expect(memoryScaleOf('eslint-lint', {})?.programInChildren).toBe(true);
    expect(memoryScaleOf('structure', {})?.programInChildren).toBe(true);
    expect(memoryScaleOf('typescript-typecheck', {})?.programInChildren).toBe(true);
  });
});
