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

  it('keeps the configured excludes', async () => {
    const ignored = ignoredBy({ exclude: ['src/legacy/**'] });

    expect(await ignored('src/legacy/a.ts')).toBe(true);
    expect(await ignored('src/live/a.ts')).toBe(false);
  });

  it('matches a generated path literally, whatever glob syntax its name holds', () => {
    expect(literalGlob('src/[id]/{a,b}*.ts')).toBe(String.raw`src/\[id\]/\{a,b\}\*.ts`);
  });
});
