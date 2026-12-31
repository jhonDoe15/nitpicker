import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { afterEach, describe, expect, it } from 'vitest';
import { referenceBuild } from './build-ahead.mts';

const folders: string[] = [];

const MARK = `import { appendFileSync } from 'node:fs';
appendFileSync(new URL('./built', import.meta.url), 'built\\n');
`;

function checkout(script: string = MARK) {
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

afterEach(async () => {
  await referenceBuild.built();
  for (const folder of folders.splice(0)) {
    rmSync(folder, { recursive: true, force: true });
  }
});

describe('building the rule reference ahead of the report', () => {
  it('runs the generator once and is done when it has exited', async () => {
    const { built, data, generator } = checkout();
    referenceBuild.allow({ data, generator });
    referenceBuild.start();
    referenceBuild.start();
    await referenceBuild.built();
    expect(readFileSync(built, 'utf8')).toBe('built\n');
  });

  it('builds again for the next run of the same process', async () => {
    const { built, data, generator } = checkout();
    async function run(): Promise<string> {
      referenceBuild.allow({ data, generator });
      referenceBuild.start();
      await referenceBuild.built();
      return readFileSync(built, 'utf8');
    }
    const first = await run();

    expect([first, await run()]).toEqual(['built\n', 'built\nbuilt\n']);
  });

  it('starts nothing for a run that did not allow it', async () => {
    const { built, data, generator } = checkout();
    referenceBuild.allow({ data, generator });
    await referenceBuild.built();
    referenceBuild.start();
    await referenceBuild.built();
    expect(existsSync(built)).toBe(false);
  });

  it('leaves a failed build to the first read, which reports it', async () => {
    const { data, generator } = checkout('process.exitCode = 1;\n');
    referenceBuild.allow({ data, generator });
    referenceBuild.start();
    await expect(referenceBuild.built()).resolves.toBeUndefined();
  });

  it('starts nothing without a generator, as in an installed package', async () => {
    const { data, generator } = checkout();
    rmSync(generator);
    referenceBuild.allow({ data, generator });
    referenceBuild.start();
    await expect(referenceBuild.built()).resolves.toBeUndefined();
  });
});
