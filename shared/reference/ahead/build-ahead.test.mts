import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { afterEach, describe, expect, it } from 'vitest';
import { referenceBuild } from './build-ahead.mts';

const folders: string[] = [];

function checkout(script: string) {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-reference-ahead-'));
  folders.push(root);
  const generator = path.join(root, 'generator.mjs');
  writeFileSync(generator, script);
  return {
    built: path.join(root, 'built'),
    data: pathToFileURL(`${root}/rules/`),
    generator: pathToFileURL(generator),
  };
}

const MARK = `import { writeFileSync } from 'node:fs';
writeFileSync(new URL('./built', import.meta.url), process.argv[2]);
`;

afterEach(() => {
  for (const folder of folders.splice(0)) {
    rmSync(folder, { recursive: true, force: true });
  }
});

describe('building the rule reference ahead of the report', () => {
  it('runs the generator for the missing data and is done when it has exited', async () => {
    const { built, data, generator } = checkout(MARK);
    referenceBuild.start({ data, generator });
    await referenceBuild.built();
    expect(existsSync(built)).toBe(true);
  });

  it('leaves a failed build to the first read, which reports it', async () => {
    const { data, generator } = checkout('process.exitCode = 1;\n');
    referenceBuild.start({ data, generator });
    await expect(referenceBuild.built()).resolves.toBeUndefined();
  });

  it('starts nothing without a generator, as in an installed package', async () => {
    const { built, data, generator } = checkout(MARK);
    rmSync(generator);
    referenceBuild.start({ data, generator });
    await referenceBuild.built();
    expect(existsSync(built)).toBe(false);
  });
});
