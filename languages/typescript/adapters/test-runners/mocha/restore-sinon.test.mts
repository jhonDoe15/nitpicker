import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { mochaHooks } from './restore-sinon.mts';

type InstalledSinon = {
  stub(object: object, name: string): { returns(value: unknown): unknown };
  replace(object: object, name: string, fake: unknown): unknown;
  replaceGetter(object: object, name: string, fake: () => unknown): unknown;
  restore(): void;
};

const sinon = createRequire(import.meta.url)('sinon') as InstalledSinon;
const temporary: string[] = [];

function project(files: Readonly<Record<string, unknown>>): string {
  const root = mkdtempSync(path.join(tmpdir(), 'restore-sinon-'));
  temporary.push(root);
  for (const [name, content] of Object.entries({ 'package.json': { name: 'p' }, ...files })) {
    const file = path.join(root, name);
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, typeof content === 'string' ? content : JSON.stringify(content));
  }
  return root;
}

async function hooksFor(root: string): Promise<Awaited<ReturnType<typeof mochaHooks>>> {
  vi.spyOn(process, 'cwd').mockReturnValue(root);
  return mochaHooks();
}

afterEach(() => {
  vi.restoreAllMocks();
});

afterAll(() => {
  for (const root of temporary) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe('mochaHooks with the installed sinon', () => {
  let hooks: Awaited<ReturnType<typeof mochaHooks>>;
  const target = { answer: () => 'real', count: () => 1, other: () => 'real' };

  beforeAll(async () => {
    hooks = await mochaHooks();
  });

  function inOneTest(body: () => void): void {
    hooks.beforeEach?.();
    body();
    hooks.afterEach?.();
  }

  it('restores what a test stubbed and replaced', () => {
    inOneTest(() => {
      sinon.replace(target, 'answer', () => 'fake');
      sinon.stub(target, 'count').returns(2);
      expect([target.answer(), target.count()]).toStrictEqual(['fake', 2]);
    });

    expect([target.answer(), target.count()]).toStrictEqual(['real', 1]);
  });

  it('restores a double replaced through an accessor', () => {
    const accessed = {
      current: 'real',
      get name(): string {
        return this.current;
      },
      set name(value: string) {
        this.current = value;
      },
    };
    inOneTest(() => {
      sinon.replaceGetter(accessed, 'name', () => 'got');
      expect(accessed.name).toBe('got');
    });

    expect(accessed.name).toBe('real');
  });

  it('keeps a double made outside any test until the suite restores it', () => {
    sinon.stub(target, 'other').returns('suite');
    inOneTest(() => {
      expect(target.other()).toBe('suite');
    });

    expect(target.other()).toBe('suite');
    sinon.restore();
    expect(target.other()).toBe('real');
  });

  it('replaces outside a test with the default sandbox', () => {
    sinon.replace(target, 'answer', () => 'outside');

    expect(target.answer()).toBe('outside');
    sinon.restore();
    expect(target.answer()).toBe('real');
  });
});

describe('mochaHooks without a usable sinon', () => {
  it('adds no hooks when the project has no sinon', async () => {
    await expect(hooksFor(project({}))).resolves.toStrictEqual({});
  });

  it('names the project when sinon cannot be looked up', async () => {
    const root = project({ 'package.json': '{' });

    await expect(hooksFor(root)).rejects.toThrow(
      `Could not look up sinon for ${path.join(root, 'package.json')}`,
    );
  });

  it.each([
    ['no exports', {}],
    ['a string export', { exports: './index.js' }],
    [
      'an export outside the package',
      { exports: { import: '../outside.mjs', require: './index.js' } },
    ],
  ])('hooks only the required sinon when the manifest has %s', async (_name, manifest) => {
    const root = project({
      'node_modules/sinon/package.json': { name: 'sinon', main: './index.js', ...manifest },
      'node_modules/sinon/index.js':
        "exports.createSandbox = () => ({ restore: () => exports.log.push('restored') }); exports.log = [];",
    });
    const hooks = await hooksFor(root);

    hooks.beforeEach?.();
    hooks.afterEach?.();

    const installed: unknown = createRequire(path.join(root, 'package.json'))('sinon');
    expect(installed).toMatchObject({ log: ['restored'] });
  });
});

const OLDER_SINON = `
exports.log = [];
exports.fakes = [];
exports.getFakes = () => exports.fakes;
exports.sandbox = undefined;
exports.createSandbox = () => exports.sandbox;
exports.replace = () => 'replaced by default';
`;

type OlderSinon = {
  log: string[];
  fakes: unknown[];
  sandbox: object | undefined;
  replace: () => unknown;
  restore: () => void;
};

describe('mochaHooks with a sinon that offers less', () => {
  async function older(): Promise<{
    hooks: Awaited<ReturnType<typeof mochaHooks>>;
    fake: OlderSinon;
  }> {
    const root = project({
      'node_modules/sinon/package.json': { name: 'sinon', main: './index.js' },
      'node_modules/sinon/index.js': OLDER_SINON,
    });
    const hooks = await hooksFor(root);
    return { hooks, fake: createRequire(path.join(root, 'package.json'))('sinon') as OlderSinon };
  }

  it('restores only the fakes that can restore themselves', async () => {
    const { hooks, fake } = await older();
    hooks.beforeEach?.();
    fake.fakes.push({}, undefined, { restore: () => fake.log.push('restored') });

    hooks.afterEach?.();

    expect(fake.log).toStrictEqual(['restored']);
    expect(fake.fakes).toStrictEqual([]);
  });

  it('leaves the fakes alone when no test hook marked a start', async () => {
    const { hooks, fake } = await older();
    fake.fakes.push({ restore: () => fake.log.push('restored') });

    hooks.afterEach?.();

    expect(fake.log).toStrictEqual([]);
    expect(fake.fakes).toHaveLength(1);
  });

  it('replaces through the default before a test and does nothing on a sandbox without it', async () => {
    const { hooks, fake } = await older();
    expect(fake.replace()).toBe('replaced by default');
    fake.sandbox = {};
    hooks.beforeEach?.();

    expect(fake.replace()).toBeUndefined();
    fake.restore();
  });

  it('leaves a module build with no default export alone', async () => {
    const root = project({
      'node_modules/sinon/package.json': {
        name: 'sinon',
        exports: { import: './esm.mjs', require: './index.js' },
      },
      'node_modules/sinon/index.js': OLDER_SINON,
      'node_modules/sinon/esm.mjs':
        "export function createSandbox() { log.push('imported'); } export const log = [];",
    });
    const hooks = await hooksFor(root);

    hooks.beforeEach?.();

    const imported: unknown = await import(path.join(root, 'node_modules/sinon/esm.mjs'));
    expect(imported).toMatchObject({ log: [] });
  });
});
