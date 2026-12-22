import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import type TypeScript from 'typescript';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import {
  type TypedServer,
  startTypedServer,
} from '../../../../../shared/engine/typed-server/typed-server.mts';
import { nativeCompilerPath } from '../../typed-engine/compiler-binary.mts';
import { loadTypeScript, preEmitResult } from '../typescript-program.mts';
import { servedCollected } from './served-diagnostics.mts';
import { projectFiles } from '../reported/reported-files.mts';

const SOURCES = {
  'src/assign.ts': "const total: number = 'a';\nexport const other: string = 2;\n",
  'src/chain.ts': 'export let handler: (value: string) => void = (value: number) => {};\n',
  'src/module.ts': "import { nope } from './does-not-exist';\nexport const used = nope;\n",
  'src/syntax.ts': 'const broken = ;\n',
  'src/exported.ts': 'export function made() { return class { private x = 1; }; }\n',
  'lib/helper.ts': "export const helper: number = 'h';\n",
  'src/uses-lib.ts': "import { helper } from '../lib/helper';\nexport const twice = helper * 2;\n",
};
const OPTIONS = { strict: true, skipLibCheck: true, target: 'ES2022', lib: ['ES2022'] };
const CONFIGS = {
  'tsconfig.json': { compilerOptions: { ...OPTIONS, noEmit: true }, include: ['src'] },
  'tsconfig.declarations.json': {
    compilerOptions: { ...OPTIONS, declaration: true, emitDeclarationOnly: true, outDir: 'out' },
    include: ['src'],
  },
  'tsconfig.scoped.json': { extends: './tsconfig.json', include: ['src/assign.ts'] },
  'tsconfig.unknown-option.json': {
    compilerOptions: { ...OPTIONS, noEmit: true, fooBar: true },
    include: ['src'],
  },
  'tsconfig.empty.json': { compilerOptions: OPTIONS, include: ['nothing'] },
  'tsconfig.removed-option.json': {
    compilerOptions: { ...OPTIONS, noEmit: true, baseUrl: '.', moduleResolution: 'node' },
    include: ['src'],
  },
};

const engine = findEngine(process.env);
const compiler = nativeCompilerPath({ compiler: 'tsgo', environment: process.env });
const runnable = engine !== undefined && compiler !== undefined;

let root: string;
let ts: typeof TypeScript;
let server: TypedServer | undefined;

beforeAll(async () => {
  ts = loadTypeScript(PACKAGE_ROOT);
  root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-served-typecheck-')));
  mkdirSync(path.join(root, 'src'));
  mkdirSync(path.join(root, 'lib'));
  for (const [file, text] of Object.entries(SOURCES)) writeFileSync(path.join(root, file), text);
  for (const [file, config] of Object.entries(CONFIGS)) {
    writeFileSync(path.join(root, file), JSON.stringify(config));
  }
  if (runnable) {
    server = await startTypedServer(process.env, { binary: engine });
  }
});

afterAll(async () => {
  await server?.close();
  rmSync(root, { recursive: true, force: true });
});

type Seen = readonly (string | number | undefined)[];

async function seen(
  config: string,
  environment: Record<string, string>,
  reported = true,
): Promise<unknown> {
  let result: Awaited<ReturnType<typeof preEmitResult>>;
  try {
    result = await preEmitResult({
      ts,
      engine: 'native',
      configPath: path.join(root, config),
      configName: config,
      projectRoot: root,
      projectNative: undefined,
      scopedConfigPath:
        config === 'tsconfig.json' ? path.join(root, 'tsconfig.scoped.json') : undefined,
      environment,
      ...(reported ? { reportsFile: projectFiles(path.join(root, 'src')) } : {}),
    });
  } catch (error) {
    return { error: String(error) };
  }
  const rows: Seen[] = result.diagnostics.map((diagnostic) => [
    diagnostic.file?.fileName,
    diagnostic.start,
    diagnostic.length,
    diagnostic.code,
    diagnostic.category,
    ts.flattenDiagnosticMessageText(diagnostic.messageText, '\n'),
  ]);
  return { rows, files: result.files };
}

describe.runIf(runnable)('the type check on the run shared compiler server', () => {
  it.each(Object.keys(CONFIGS))('reports what its own compiler reports for %s', async (config) => {
    const alone = await seen(config, {});
    const environment = server?.environment ?? {};
    const served = await seen(config, environment);
    expect(served).toEqual(alone);
    expect(await seen(config, environment, false)).toEqual(await seen(config, {}, false));
    const configPath = path.join(root, config);
    const answered = await servedCollected({
      configPath,
      scopedConfigPath: undefined,
      compiler: 'tsgo',
      environment,
    });
    expect(answered?.hasRootFiles).toBe(config !== 'tsconfig.empty.json');
  });

  it('takes the program files of a scoped type check from the shared server', async () => {
    const answered = await servedCollected({
      configPath: path.join(root, 'tsconfig.json'),
      scopedConfigPath: path.join(root, 'tsconfig.scoped.json'),
      compiler: 'tsgo',
      environment: server?.environment ?? {},
    });
    expect(answered?.files?.scoped).toContain(path.join(root, 'src/assign.ts'));
    expect(answered?.files?.scoped).not.toContain(path.join(root, 'src/chain.ts'));
    expect(answered?.files?.complete).toContain(path.join(root, 'lib/helper.ts'));
    const reported = answered?.diagnostics.map(({ fileName, code }) => [
      path.relative(root, fileName ?? ''),
      code,
    ]);
    expect(reported).toEqual([
      ['src/syntax.ts', 1109],
      ['lib/helper.ts', 2322],
      ['src/assign.ts', 2322],
      ['src/assign.ts', 2322],
      ['src/chain.ts', 2322],
      ['src/module.ts', 2307],
    ]);
  });

  it('asks only for the diagnostics of the files in the reported folder', async () => {
    const answered = await servedCollected({
      configPath: path.join(root, 'tsconfig.json'),
      scopedConfigPath: undefined,
      compiler: 'tsgo',
      environment: server?.environment ?? {},
      reportedRoot: path.join(root, 'src'),
    });
    const reported = answered?.diagnostics.map(({ fileName, code }) => [
      path.relative(root, fileName ?? ''),
      code,
    ]);
    expect(reported).toEqual([
      ['src/syntax.ts', 1109],
      ['src/assign.ts', 2322],
      ['src/assign.ts', 2322],
      ['src/chain.ts', 2322],
      ['src/module.ts', 2307],
    ]);
  });

  it('reports the same again after a file changed between calls', async () => {
    const config = 'tsconfig.json';
    await seen(config, server?.environment ?? {});
    writeFileSync(
      path.join(root, 'src/assign.ts'),
      'export const fixed: number = 1;\nconst gone = ;\n',
    );
    const served = await seen(config, server?.environment ?? {});
    expect(served).toEqual(await seen(config, {}));
  });
});
