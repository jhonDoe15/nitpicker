import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  nestedCheckout,
  useGitCheckouts,
} from '../../../../core/diff/git/test-support/git-checkout.mts';
import { fieldOf, textsOf } from '../../../../shared/values/readers.mts';
import { globMatcher } from '../layout.mts';
import {
  readDefaultJscpd,
  readDefaultKnip,
  readDefaultTsconfig,
} from './test-support/layout-readers.mts';
import { customLayout, trackTemporaryRoot } from './test-support/layout-config-loading.mts';
import {
  compareText,
  layoutTransformFor,
  resolveLayout,
  sortedUnique,
} from './test-support/layout-views.mts';
import {
  isCustomLayout,
  layoutJscpdConfig,
  layoutKnipConfig,
  layoutStrykerTsconfig,
  layoutTsconfig,
} from '../project-configs/typescript/layout-rewrites.mts';
import { resolveHeadPolicy } from '../head-policy.mts';

const { gitCheckout } = useGitCheckouts();

describe('resolveLayout', () => {
  it('marks the layout colocated only when no test root exists in the project', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-colocated-policy-'));
    trackTemporaryRoot(root);
    expect(resolveHeadPolicy({}, root).layout).toEqual({ colocatedTests: true });
    expect(resolveHeadPolicy({ layout: { testRoots: ['spec'] } }, root).layout).toEqual({
      testRoots: ['spec'],
      colocatedTests: true,
    });
    mkdirSync(path.join(root, 'tests'));
    expect(resolveHeadPolicy({}, root).layout).toEqual({});
    expect(resolveHeadPolicy({}).layout).toEqual({});
  });

  it('derives globs, roots and predicates from custom roots', () => {
    expect(customLayout.sourceGlobs).toEqual(['lib/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}']);
    expect(customLayout.testGlobs).toEqual([
      'spec/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      'lib/**/*.{test,spec}.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      'lib/**/*.e2e-spec.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
    ]);
    expect(customLayout.graphRoots).toEqual(['lib', 'spec']);
    expect(customLayout.graphIncludeOnly).toBe('^(lib|spec)(?:/|$)');
    expect(customLayout.isSourceFile('lib/service.ts')).toBe(true);
    expect(customLayout.isSourceFile('src/service.ts')).toBe(false);
    expect(customLayout.isTestFile('spec/service.test.ts')).toBe(true);
    expect(customLayout.isTestFile('lib/service.spec.ts')).toBe(true);
    expect(customLayout.isTestFile('lib/__tests__/service.ts')).toBe(true);
    expect(customLayout.isTestFile('test/service.test.ts')).toBe(false);
    expect(customLayout.isSourceFile('lib/service.test.ts')).toBe(false);
    expect(customLayout.isRunnableTestFile('spec/helper.ts')).toBe(false);
    expect(customLayout.isTestFixture('/repo/spec/fixtures/app.ts')).toBe(true);
    expect(customLayout.isTestFixture('/repo/tests/fixtures/app.ts')).toBe(false);
    expect(customLayout.isTestFixture('/repo/lib/__tests__/fixtures/app.ts')).toBe(true);
    expect(customLayout.isTestFixture('/repo/lib/fixtures/app.ts')).toBe(false);
    expect(customLayout.sourceRootOf('/repo/lib/a.ts')).toBe('lib');
  });
  it('counts test-support/ under the source roots as test code only in a colocated layout', () => {
    const colocated = resolveLayout({ sourceRoots: ['lib'], colocatedTests: true });
    expect(colocated.testSupportGlobs).toEqual(['lib/**/test-support/**']);
    expect(colocated.isTestFile('lib/feature/test-support/make.ts')).toBe(true);
    expect(colocated.isSourceFile('lib/feature/test-support/make.ts')).toBe(false);
    expect(colocated.isRunnableTestFile('lib/feature/test-support/make.ts')).toBe(false);
    expect(colocated.isSourceFile('lib/feature/support/make.ts')).toBe(true);
    expect(customLayout.testSupportGlobs).toEqual([]);
    expect(customLayout.isSourceFile('lib/feature/test-support/make.ts')).toBe(true);
    expect(customLayout.isTestFile('lib/feature/test-support/make.ts')).toBe(false);
  });
  it('treats exclude globs as excluded from source, test and graph analysis', () => {
    expect(customLayout.isExcluded('lib/legacy/old.ts')).toBe(true);
    expect(customLayout.isExcluded('lib/live/new.ts')).toBe(false);
    expect(customLayout.isSourceFile('lib/legacy/old.ts')).toBe(false);
    expect(customLayout.isSourceUnderRoot('lib/legacy/old.ts', 'lib')).toBe(false);
    expect(customLayout.isSourceUnderRoot('lib/live/new.ts', 'lib')).toBe(true);
    expect(sortedUnique(customLayout.excludedGlobs)).toEqual([
      '**/node_modules/**',
      'build/**',
      'coverage/**',
      'dist/**',
      'generated/**',
      'lib/legacy/**',
      'reports/quality/**',
      'target/**',
    ]);
    expect(new RegExp(customLayout.excludePattern ?? '(?!)').test('lib/legacy/old.ts')).toBe(true);
    expect(new RegExp(customLayout.excludePattern ?? '(?!)').test('lib/live/new.ts')).toBe(false);
    expect(resolveLayout().excludePattern).toBeUndefined();
  });
  it('lists project code files under the roots without excluded files', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-layout-test-'));
    trackTemporaryRoot(root);
    for (const file of ['lib/a.ts', 'lib/legacy/b.ts', 'spec/a.test.ts', 'src/ignored.ts']) {
      const filePath = path.join(root, file);
      mkdirSync(path.dirname(filePath), { recursive: true });
      writeFileSync(filePath, 'export {};\n');
    }
    expect(customLayout.projectCodeFiles(root).toSorted(compareText)).toEqual([
      'lib/a.ts',
      'spec/a.test.ts',
    ]);
  });
  it('lists the code files of a Git checkout without ignored folders and nested checkouts', () => {
    const code = 'export {};\n';
    const root = gitCheckout(
      {
        'src/a.ts': code,
        'src/generated/b.ts': code,
        ...nestedCheckout('src/agent', { 'c.ts': code }),
      },
      ['src/generated/'],
    );

    expect(resolveLayout().projectCodeFiles(root)).toEqual(['src/a.ts']);
  });
  it('keeps the default layout identical to the previous fixed roots', () => {
    const layout = resolveLayout();
    expect(layout.sourceRoots).toEqual(['src']);
    expect(layout.testRoots).toEqual(['test', 'tests', '__tests__', 'e2e']);
    expect(layout.graphIncludeOnly).toBe('^(src|test|tests|__tests__|e2e)(?:/|$)');
  });
});
describe('globMatcher', () => {
  it.each([
    ['lib/legacy/**', 'lib/legacy/a/b.ts', true],
    ['lib/legacy/**', 'lib/legacy', false],
    ['lib/legacy/**', 'lib/other/a.ts', false],
    ['**/dist/**', 'dist/a.js', true],
    ['**/dist/**', 'pkg/dist/a.js', true],
    ['**/*.d.ts', 'a/b.d.ts', true],
    ['**/*.d.ts', 'a/b.ts', false],
    ['src/*.ts', 'src/a.ts', true],
    ['src/*.ts', 'src/a/b.ts', false],
    ['lib/**/*.{ts,mts}', 'lib/a/b.mts', true],
    ['lib/**/*.{ts,mts}', 'lib/a/b.js', false],
    ['a?.ts', 'ab.ts', true],
    ['a.b/**', 'aXb/c.ts', false],
  ])('%s against %s is %s and agrees with path.matchesGlob', (glob, value, expected) => {
    expect(globMatcher(glob).test(value)).toBe(expected);
    expect(path.posix.matchesGlob(value, glob)).toBe(expected);
  });
});
describe('layout-aware tool configurations', () => {
  const sorted = (values: readonly string[]) => values.toSorted(compareText);
  const defaultLayout = resolveLayout();
  it('reproduce the shipped JSON configurations for the default layout', () => {
    const rewrites = {
      'tsconfig.quality.json': layoutTsconfig,
      'tsconfig.stryker.json': layoutStrykerTsconfig,
    };
    const pairs = Object.entries(rewrites).map(([name, rewrite]) => {
      const base = readDefaultTsconfig(name);
      return { base, rewritten: rewrite(base, defaultLayout) };
    });
    expect(pairs.map(({ rewritten }) => sorted(rewritten.include))).toEqual(
      pairs.map(({ base }) => sorted(base.include)),
    );
    expect(pairs.map(({ rewritten }) => rewritten.exclude)).toEqual(
      pairs.map(({ base }) => base.exclude),
    );
    const knip = readDefaultKnip('knip.json');
    const rewrittenKnip = layoutKnipConfig(knip, defaultLayout);
    const keys = ['entry', 'project', 'ignore'];
    expect(keys.map((key) => sorted(textsOf(fieldOf(rewrittenKnip, key))))).toEqual(
      keys.map((key) => sorted(textsOf(fieldOf(knip, key)))),
    );
    const jscpd = readDefaultJscpd('jscpd.json');
    expect(layoutJscpdConfig(jscpd, defaultLayout)).toEqual(jscpd);
  });
  it('link the shipped files unchanged for the default layout', () => {
    const names = ['knip.json', 'jscpd.json'];
    expect(names.map((name) => layoutTransformFor(name, defaultLayout))).toEqual(
      names.map(() => undefined),
    );
    expect(layoutTransformFor('knip.json', customLayout)).toBeTypeOf('function');
    expect(layoutTransformFor('vitest.quality.config.ts', customLayout)).toBeUndefined();
  });
  it('uses glob-safe entries and keeps dependencies and config files out for the project root', () => {
    const rootLayout = resolveLayout({ sourceRoots: ['.'] });
    const tsconfig = layoutTsconfig(readDefaultTsconfig('tsconfig.quality.json'), rootLayout);

    expect(tsconfig.include).toEqual([
      '**/*',
      'test/**/*',
      'tests/**/*',
      '__tests__/**/*',
      'e2e/**/*',
      'vitest*.ts',
    ]);
    expect(sorted(tsconfig.exclude)).toEqual([
      '**/.*/**',
      '**/node_modules/**',
      '*.conf.cjs',
      '*.conf.js',
      '*.config.cjs',
      '*.config.cts',
      '*.config.js',
      '*.config.mjs',
      '*.config.mts',
      '*.config.ts',
      '.*rc.cjs',
      '.*rc.js',
      '.*rc.json',
      '.*rc.mjs',
      '.*rc.ts',
      '.git/**',
      'Gruntfile.cjs',
      'Gruntfile.js',
      'Gruntfile.mjs',
      'Gruntfile.ts',
      'Gulpfile.cjs',
      'Gulpfile.js',
      'Gulpfile.mjs',
      'Gulpfile.ts',
      'babel.config.*',
      'bench/**',
      'benchmark/**',
      'benchmarks/**',
      'build/**',
      'coverage/**',
      'dist/**',
      'docs/**',
      'example/**',
      'examples/**',
      'generated/**',
      'gruntfile.cjs',
      'gruntfile.js',
      'gruntfile.mjs',
      'gruntfile.ts',
      'gulpfile.cjs',
      'gulpfile.js',
      'gulpfile.mjs',
      'gulpfile.ts',
      'jest.setup.*',
      'out/**',
      'public/**',
      'reports/quality/**',
      'storybook-static/**',
      'target/**',
      'temp/**',
      'tmp/**',
      'vitest.setup.*',
    ]);
    expect(tsconfig.exclude.filter((entry) => entry.includes('{'))).toEqual([]);
    expect(layoutTransformFor('knip.json', rootLayout)).toBeTypeOf('function');
  });
  it('move the roots and add the exclude globs for a custom layout', () => {
    const tsconfig = layoutTsconfig(readDefaultTsconfig('tsconfig.quality.json'), customLayout);
    expect(tsconfig.include).toEqual(['lib/**/*', 'spec/**/*', 'vitest*.ts']);
    expect(sortedUnique(tsconfig.exclude)).toEqual([
      '**/node_modules/**',
      'build/**',
      'coverage/**',
      'dist/**',
      'generated/**',
      'lib/legacy/**',
      'reports/quality/**',
      'target/**',
    ]);

    const knip = layoutKnipConfig(readDefaultKnip('knip.json'), customLayout);
    expect(sortedUnique(knip.entry)).toEqual([
      '.mocharc.{js,cjs,mjs}',
      'jest.config.{ts,mts}',
      'lib/main.ts',
      'lib/main/composition-root.{ts,tsx,mts,js,jsx,mjs}',
      'lib/main/composition-root/index.{ts,tsx,mts,js,jsx,mjs}',
      'lib/main/jest.config.{ts,mts}',
      'lib/main/main.ts',
      'lib/main/server.ts',
      'lib/main/vitest.config.ts',
      'lib/server.ts',
      'spec/fixtures/*harness*.{ts,mts,mjs}',
      'spec/jest.config.{ts,mts}',
      'spec/vitest.config.ts',
      'vitest.config.ts',
      'vitest.quality.config.ts',
    ]);
    expect(sortedUnique(knip.project)).toEqual([
      '*.config.{ts,mts,mjs}',
      'lib/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      'spec/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
    ]);
    expect([...knip.entry, ...knip.project, ...knip.ignore].join(' ')).not.toMatch(/\bsrc\//);
    expect(sortedUnique(knip.ignore)).toEqual([
      '.nitpicker-*',
      '.stryker-tmp/**',
      'coverage/**',
      'lib/**/*.d.ts',
      'lib/legacy/**',
      'reports/quality/**',
    ]);

    const jscpd = layoutJscpdConfig(readDefaultJscpd('jscpd.json'), customLayout);
    expect(jscpd.path).toEqual(['lib', 'spec']);
    expect(sortedUnique(jscpd.ignore)).toEqual([
      '**/*.d.ts',
      '**/.stryker-tmp/**',
      '**/node_modules/**',
      'build/**',
      'coverage/**',
      'dist/**',
      'generated/**',
      'lib/legacy/**',
      'reports/quality/**',
      'target/**',
    ]);
  });
  it('add the configured entry points to the knip entries', () => {
    const layout = { ...customLayout, entryPoints: ['lib/tools/*-runner.mjs'] };

    const knip = layoutKnipConfig(readDefaultKnip('knip.json'), layout);

    expect(sortedUnique(knip.entry)).toEqual([
      '.mocharc.{js,cjs,mjs}',
      'jest.config.{ts,mts}',
      'lib/main.ts',
      'lib/main/composition-root.{ts,tsx,mts,js,jsx,mjs}',
      'lib/main/composition-root/index.{ts,tsx,mts,js,jsx,mjs}',
      'lib/main/jest.config.{ts,mts}',
      'lib/main/main.ts',
      'lib/main/server.ts',
      'lib/main/vitest.config.ts',
      'lib/server.ts',
      'lib/tools/*-runner.mjs',
      'spec/fixtures/*harness*.{ts,mts,mjs}',
      'spec/jest.config.{ts,mts}',
      'spec/vitest.config.ts',
      'vitest.config.ts',
      'vitest.quality.config.ts',
    ]);
  });
  it('count entry points as a custom layout', () => {
    expect(isCustomLayout({ ...resolveLayout(), entryPoints: ['tools/run.mjs'] })).toBe(true);
    expect(isCustomLayout(resolveLayout())).toBe(false);
  });
  it('compare the test roots with the executed ones when none are given', () => {
    const layout = resolveLayout();

    expect(isCustomLayout({ ...layout, executedTestRoots: undefined })).toBe(true);
    expect(isCustomLayout({ ...layout, executedTestRoots: layout.testRoots })).toBe(true);
  });
  it('roots a source folder entry at the project root without a suffix', () => {
    const knip = { entry: ['src'], project: ['src/**'], ignore: [] };

    const rewritten = layoutKnipConfig(knip, resolveLayout({ sourceRoots: ['.'] }));

    expect([rewritten.entry, rewritten.project]).toEqual([['.'], ['**']]);
  });
});
