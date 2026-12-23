import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../shared/test-support/scratch-trees.mts';
import { entry } from '../../entry.mts';
import { memoryScaleOf, withSizeScales } from './memory-scales.mts';
import { memoryEstimate } from '../../../../core/diff/execution/preparation/project-size.mts';

const tree = scratchTrees('nitpicker-memory-scales-');

function projectWithTsconfig(config = '{}'): string {
  return tree({ 'tsconfig.json': config });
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
  it('keeps only room for a handed-back design check when the typed server holds structure', () => {
    expect(estimate('structure', {})).toBe(3150);
    expect(estimate('structure', SERVED)).toBe(1300);
    expect(estimate('structure', { NITPICKER_TYPED_SERVER: 'off' })).toBe(3150);
  });

  it('counts no program for a type check the shared typed server answers', () => {
    expect(estimate('typescript-typecheck', SERVED)).toBe(300);
    expect(estimate('typescript-typecheck', { NITPICKER_TYPED_SERVER: 'off' })).toBe(2150);
  });

  it('keeps the type check program when the config must be rewritten for TypeScript 7', () => {
    expect(estimate('typescript-typecheck', SERVED, TS7_REWRITE)).toBe(2150);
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
    ).toBe(2150);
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

  it('keeps the type check program for a config the native engine cannot take', () => {
    expect(
      estimate('typescript-typecheck', SERVED, '{ "compilerOptions": { "module": "amd" } }'),
    ).toBe(2150);
  });

  it('keeps the lint program, because tsgolint and the residual ESLint pass build their own', () => {
    expect(estimate('eslint-lint', SERVED)).toBe(2150);
  });

  it('marks the lint, structure and type check programs as held by processes their runners start', () => {
    expect(memoryScaleOf('eslint-lint', {})?.programInChildren).toBe(true);
    expect(memoryScaleOf('structure', {})?.programInChildren).toBe(true);
    expect(memoryScaleOf('typescript-typecheck', {})?.programInChildren).toBe(true);
  });
});
