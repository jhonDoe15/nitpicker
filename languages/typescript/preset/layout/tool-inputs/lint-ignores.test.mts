import { ESLint } from 'eslint';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { resolveLayoutFor } from '../../layout.mts';
import { strictSyntaxConfigFor } from '../../eslint-config/strict.mts';
import { literalGlob } from './lint-ignores.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-lint-ignores-'));

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function ignoredBy(policy: Parameters<typeof resolveLayoutFor>[0]) {
  const eslint = new ESLint({
    cwd: root,
    overrideConfigFile: true,
    overrideConfig: strictSyntaxConfigFor(resolveLayoutFor(policy)),
  });
  return async (file: string) => eslint.isPathIgnored(path.join(root, file));
}

describe('files the lint pass leaves alone', () => {
  it('skips files that carry a generator marker, and lints the same code elsewhere', async () => {
    const ignored = ignoredBy({ generatedFiles: ['src/api.generated.ts', 'src/[id]/page(1).ts'] });

    expect(await ignored('src/api.generated.ts')).toBe(true);
    expect(await ignored('src/[id]/page(1).ts')).toBe(true);
    expect(await ignored('src/api.ts')).toBe(false);
    expect(await ignored('src/i/page1.ts')).toBe(false);
  });

  it.each([
    'fixtures/page.ts',
    'test/regressions/fixtures/Tabs/RTL.js',
    'src/__fixtures__/dist/index.js',
    'src/transforms/__testfixtures__/input.js',
    'src/deprecations/alert-classes/test-cases/actual.js',
    'src/v5.0.0/rename-prop.test/actual.js',
    'src/v5.0.0/rename-prop.test/expected.js',
    'src/theme.actual.js',
    'src/theme.expected.ts',
    'tests/javascript/dist.bundle.js',
    'vendor/chart.min.js',
  ])('skips the input or expected output of another tool: %s', async (file) => {
    expect(await ignoredBy({})(file)).toBe(true);
  });

  it.each(['src/feature.ts', 'src/fixture.ts', 'src/actual.js', 'src/min.js'])(
    'lints project code with a similar name: %s',
    async (file) => {
      expect(await ignoredBy({})(file)).toBe(false);
    },
  );

  it('keeps the configured excludes', async () => {
    const ignored = ignoredBy({ exclude: ['src/legacy/**'] });

    expect(await ignored('src/legacy/a.ts')).toBe(true);
    expect(await ignored('src/live/a.ts')).toBe(false);
  });

  it('matches a generated path literally, whatever glob syntax its name holds', () => {
    expect(literalGlob('src/[id]/{a,b}*.ts')).toBe(String.raw`src/\[id\]/\{a,b\}\*.ts`);
  });
});
