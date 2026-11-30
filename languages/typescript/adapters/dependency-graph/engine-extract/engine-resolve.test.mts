import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { ENGINE_SWITCH, engineExtraction } from './engine-dependencies.mts';

const hasEngine = findEngine(process.env) !== undefined;
const POLICY_TSCONFIG = path.resolve(
  import.meta.dirname,
  '../../../preset/defaults/tsconfig.quality.json',
);
const CRUISER = new URL('../', import.meta.resolve('dependency-cruiser'));
const NAMES = ['./b', './c', './d', './e.js', './f.json', '../up/g', './h', './i', './missing'];
const ANSWERED = ['./b', './c', './f.json', '../up/g', './h', './i'];

const FILES: Readonly<Record<string, string>> = {
  'src/a.ts': `${NAMES.map((name) => `import '${name}';`).join('\n')}\n`,
  'src/b.ts': '',
  'src/b.js': '',
  'src/c/index.tsx': '',
  'src/d/package.json': '{"main":"./lib.js"}',
  'src/d/lib.js': '',
  'src/e.ts': '',
  'src/f.json': '{}',
  'up/g.ts': '',
  'src/h': '',
  'src/h.ts': '',
  'src/i.ts': '',
  'src/i/index.ts': '',
};

const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-resolve-'));
for (const [file, text] of Object.entries(FILES)) {
  mkdirSync(path.dirname(path.join(folder, file)), { recursive: true });
  writeFileSync(path.join(folder, file), text);
}

afterAll(() => {
  rmSync(folder, { recursive: true, force: true });
});

type Call = (...args: unknown[]) => unknown;

function callable(value: unknown): value is Call {
  return typeof value === 'function';
}

function callOf(module: unknown, name: string): Call {
  const member = fieldOf(module, name);
  if (!callable(member)) {
    throw new Error(`dependency-cruiser has no ${name} function`);
  }
  return member;
}

async function cruiserResolve(extensions: readonly string[], name: string): Promise<string> {
  const normalize = callOf(
    await import(new URL('main/resolve-options/normalize.mjs', CRUISER).href),
    'default',
  );
  const resolve = callOf(
    await import(new URL('extract/resolve/resolve.mjs', CRUISER).href),
    'resolve',
  );
  const options = await normalize(
    {},
    {
      preserveSymlinks: true,
      tsConfig: { fileName: POLICY_TSCONFIG },
      enhancedResolveOptions: { extensions },
    },
    {},
  );
  return String(resolve(name, path.join(folder, 'src'), options));
}

describe('relative name resolution on the engine', () => {
  it.skipIf(!hasEngine)(
    'answers the names it can and each answer is what enhanced-resolve finds',
    async () => {
      const extensions = ['.ts', '.tsx', '.js', '.json'];
      const answers = engineExtraction(
        { baseDirectory: folder, files: ['src/a.ts'], extensions },
        { ...process.env, [ENGINE_SWITCH]: 'required' },
      ).get('src/a.ts')?.resolved;

      expect([...(answers?.keys() ?? [])].sort()).toEqual([...ANSWERED].sort());
      const matches = await Promise.all(
        ANSWERED.map(async (name) => [name, await cruiserResolve(extensions, name)] as const),
      );
      expect(answers).toEqual(new Map(matches));
    },
  );
});
