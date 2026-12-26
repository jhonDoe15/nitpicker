import { withJavascriptOracle } from '../../../../shared/engine/notices/javascript-oracle.mts';
import { withEngineNotices } from '../../../../shared/engine/notices/notice-scope.mts';
import { chmodSync, existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { nativeCompilerPath } from '../../adapters/typed-engine/compiler-binary.mts';
import { createProject, findingsOf, typedStructureOf } from './test-support/project.mts';

const race = vi.hoisted(() => ({ afterListing: (_directory: string): void => {} }));

vi.mock('node:fs', async (importOriginal) => {
  const actual = await importOriginal<typeof import('node:fs')>();
  return {
    ...actual,
    readdirSync(...args: Parameters<typeof actual.readdirSync>) {
      const entries = actual.readdirSync(...args);
      race.afterListing(String(args[0]));
      return entries;
    },
  };
});

const engine = findEngine(process.env);
const hasEngine =
  engine !== undefined && nativeCompilerPath() !== undefined && process.platform !== 'win32';
const folders: string[] = [];

afterEach(() => {
  for (const folder of folders.splice(0)) {
    rmSync(folder, { recursive: true, force: true });
  }
});

function loggingEngine(real: string): { readonly binary: string; readonly calls: () => string[] } {
  const folder = createProject({ files: { 'calls.log': '' } });
  folders.push(folder);
  const log = path.join(folder, 'calls.log');
  const binary = path.join(folder, 'engine');
  writeFileSync(binary, `#!/bin/sh\necho "$@" >> '${log}'\nexec '${real}' "$@"\n`);
  chmodSync(binary, 0o755);
  return { binary, calls: () => readFileSync(log, 'utf8').split('\n').filter(Boolean) };
}

function checksOf(call: string): string | undefined {
  return /--checks (?<checks>\S+)/u.exec(call)?.groups?.['checks'];
}

function checksAsked(calls: readonly string[]): string[] {
  return calls.map(checksOf).filter((checks) => checks !== undefined);
}

it.runIf(hasEngine)(
  'asks one engine call for unused API and design signals and reports what the Node checks report',
  () => {
    const root = createProject({
      fixture: 'signals',
      files: {
        'src/options.ts':
          'export function render(options: { title: string; verbose?: boolean }): string {\n' +
          "  return options.verbose === true ? options.title : '';\n}\n",
        'src/use.ts':
          "import { render } from './options';\n\nexport const shown = render({ title: 'a' });\n",
      },
    });
    folders.push(root);
    const counted = loggingEngine(engine ?? '');

    const viaEngine = typedStructureOf(root, {
      NITPICKER_ENGINE: counted.binary,
      NITPICKER_TYPED_ENGINE: 'required',
    });
    const viaNode = withJavascriptOracle(() => typedStructureOf(root, {}));

    expect(checksAsked(counted.calls())).toEqual(['unused-api,design']);
    expect(viaEngine).toEqual(viaNode);
    expect(
      Object.values(viaEngine).map((findings) => Array.isArray(findings) && findings.length > 0),
    ).toEqual([true, true]);
  },
);

function scriptProject(comment: string): string {
  const root = createProject({
    fixture: 'signals',
    files: {
      'src/legacy.mjs':
        `${comment}\n` +
        "export function legacy(options) {\n  return options.verbose === true ? options.title : '';\n}\n",
      'src/use.mjs':
        "import { legacy } from './legacy.mjs';\n\nexport const shown = legacy({ title: 'a' });\n",
    },
  });
  folders.push(root);
  return root;
}

it.runIf(hasEngine)(
  'answers design signals on the engine when a script declares types both compilers read alike',
  () => {
    const root = scriptProject(
      '/**\n * @param {{ title: string, verbose?: boolean }} options\n * @returns {string}\n */',
    );
    const logged = loggingEngine(engine ?? '');

    const viaEngine = typedStructureOf(root, {
      NITPICKER_ENGINE: logged.binary,
      NITPICKER_TYPED_ENGINE: 'required',
    });

    expect(checksAsked(logged.calls())).toEqual(['unused-api,design']);
    expect(viaEngine).toEqual(withJavascriptOracle(() => typedStructureOf(root, {})));
  },
);

it.runIf(hasEngine)(
  'leaves only design signals to Node when a script declares a type the compilers read differently',
  () => {
    const root = scriptProject('/** @param {?Object} options */');
    const logged = loggingEngine(engine ?? '');

    const viaEngine = typedStructureOf(root, {
      NITPICKER_ENGINE: logged.binary,
      NITPICKER_TYPED_ENGINE: 'required',
    });

    expect(checksAsked(logged.calls())).toEqual(['unused-api,design']);
    expect(viaEngine).toEqual(withJavascriptOracle(() => typedStructureOf(root, {})));
  },
);

it('reports a failed plan for its own check and still runs the other one', () => {
  const root = createProject({ files: { 'tsconfig.json': '{' } });
  folders.push(root);
  const outcome = withJavascriptOracle(() => typedStructureOf(root, {}));
  const failure = outcome['design-signals'];
  expect(outcome['unused-api']).toEqual([]);
  expect(
    typeof failure === 'object' && 'error' in failure ? failure.error.split(':')[0] : failure,
  ).toBe('The TypeScript config could not be read');
});

it('reports nothing for the checks that asked the engine and names what did not run without it', async () => {
  const root = scriptProject('/** @param {string} options */');
  const { value, runNotes, failures } = await withEngineNotices(() =>
    Promise.resolve(
      typedStructureOf(root, { NITPICKER_ENGINE: 'off', NITPICKER_TYPED_ENGINE: undefined }),
    ),
  );

  expect([value, failures]).toEqual([{ 'unused-api': [], 'design-signals': [] }, []]);
  expect(runNotes.map(({ message }) => message.split(' did not run')[0])).toEqual([
    'The unused-result, needless-parameter, repeated-caller-step and unread-result-field rules',
    'The typed fact checks (unused API, design signals, public contract use)',
  ]);
});

it('reports a failed engine run for every check that asked it', () => {
  const root = scriptProject('/** @param {string} options */');
  const outcome = typedStructureOf(root, {
    NITPICKER_ENGINE: 'off',
    NITPICKER_TYPED_ENGINE: 'required',
  });

  const failure = { error: 'NITPICKER_TYPED_ENGINE=required, but there is no engine binary' };
  expect(outcome).toEqual({ 'unused-api': failure, 'design-signals': failure });
});

it('answers a check that asked nothing of the engine when the engine run fails for the other', () => {
  const root = createProject({ files: { 'src/value.ts': 'export const value = 1;\n' } });
  folders.push(root);
  const outcome = typedStructureOf(root, {
    NITPICKER_ENGINE: 'off',
    NITPICKER_TYPED_ENGINE: 'required',
  });

  expect(outcome).toEqual({
    'unused-api': [],
    'design-signals': { error: 'NITPICKER_TYPED_ENGINE=required, but there is no engine binary' },
  });
});

function stubEngine(root: string, design: string): string {
  const stub = path.join(root, 'engine.mjs');
  writeFileSync(
    stub,
    [
      `#!${process.execPath}`,
      "import { writeFileSync } from 'node:fs';",
      'const args = process.argv.slice(2);',
      "const out = args[args.indexOf('--out') + 1];",
      `writeFileSync(out, JSON.stringify({ checks: { design: ${design}, 'unused-api': {} } }));`,
    ].join('\n'),
  );
  chmodSync(stub, 0o755);
  return stub;
}

function shownProject(): string {
  const root = createProject({
    files: {
      'src/shown.ts': 'export function shown(options: string): string {\n  return options;\n}\n',
    },
  });
  folders.push(root);
  return root;
}

it.runIf(process.platform !== 'win32')('reads the design facts the engine answers', () => {
  const root = shownProject();
  const stub = stubEngine(root, '{ types: [], callables: [] }');

  const outcome = typedStructureOf(root, { NITPICKER_ENGINE: stub });

  expect(outcome['design-signals']).toEqual([]);
});

it.runIf(process.platform !== 'win32')(
  'falls back to Node when the engine hands the design facts back',
  () => {
    const root = shownProject();
    const stub = stubEngine(root, '{ handedBack: true }');

    const outcome = typedStructureOf(root, { NITPICKER_ENGINE: stub });

    expect(outcome['design-signals']).toEqual(
      withJavascriptOracle(() => typedStructureOf(root, {}))['design-signals'],
    );
  },
);

it('finishes the design-signals scan when a folder vanishes after its parent listed it', () => {
  const root = createProject({
    manifest: { name: 'fixture', private: true, workspaces: ['packages/*'] },
    files: {
      'packages/app/package.json': { name: 'app', private: true },
      'packages/app/src/index.ts': 'export const value = 1;\n',
      'packages/lib/package.json': { name: 'lib', private: true },
      'packages/lib/scratch/run/report/jscpd-report.json': '{}\n',
    },
  });
  folders.push(root);
  const parent = path.join(root, 'packages/lib/scratch');
  const scratch = path.join(parent, 'run');
  race.afterListing = (directory) => {
    if (directory === parent) {
      rmSync(scratch, { recursive: true, force: true });
    }
  };

  try {
    expect(() => findingsOf(root)).not.toThrow();
    expect(existsSync(scratch)).toBe(false);
  } finally {
    race.afterListing = () => {};
  }
});

it('does not list the report folder of a workspace package in the design-signals scan', () => {
  const root = createProject({
    manifest: { name: 'fixture', private: true, workspaces: ['packages/*'] },
    files: {
      'packages/lib/package.json': { name: 'lib', private: true },
      'packages/lib/src/index.ts': 'export const value = 1;\n',
      'packages/lib/reports/quality/duplicates/jscpd-report.json': '{}\n',
    },
  });
  folders.push(root);
  const listed: string[] = [];
  race.afterListing = (directory) => {
    listed.push(path.relative(root, directory));
  };

  try {
    findingsOf(root);
  } finally {
    race.afterListing = () => {};
  }

  expect(listed).toContain(path.join('packages', 'lib', 'reports'));
  expect(listed.filter((directory) => directory.includes('quality'))).toEqual([]);
});
