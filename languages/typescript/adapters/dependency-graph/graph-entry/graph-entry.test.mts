import { spawnSync } from 'node:child_process';
import { mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';
import { writeFileTree } from '../../test-support/file-tree.mts';
import { compactGraphText } from '../shared-graph/compact-graph.mts';
import {
  type GraphEntryRequest,
  cruiserNodeArguments,
  GRAPH_ENTRY,
  withGraphRequestFile,
} from '../shared-graph/cruiser-process.mts';

type Run = { readonly status: number | null; readonly stdout: string; readonly stderr: string };
type Case = Omit<GraphEntryRequest, 'cruiser' | 'config' | 'projectRoot'> & {
  readonly config: string;
};
type Switches = Readonly<Record<string, string>>;

const OWN_STEPS: Switches = { NITPICKER_ENGINE: 'off' };
const CLI_FALLBACK: Switches = { NITPICKER_IMPORT_GRAPH_ENGINE: 'off' };

const CRUISER = path.join(PACKAGE_ROOT, 'node_modules', 'dependency-cruiser');
const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-graph-entry-')));

const RULES = [
  'forbidden: [',
  "  { name: 'no-src-to-test', severity: 'error', from: { path: '^src' }, to: { path: '^test' } },",
  "  { name: 'no-cycles', severity: 'warn', from: {}, to: { circular: true } },",
  "  { name: 'no-orphans', severity: 'info', from: { orphan: true }, to: {} },",
  '],',
].join('\n');

function config(options: string): string {
  return `export default {\n${RULES}\noptions: { ${options} },\n};\n`;
}

writeFileTree(root, {
  'package.json': '{"name":"p","type":"module","dependencies":{"left-pad":"1"}}\n',
  'tsconfig.json': '{"compilerOptions":{"baseUrl":".","paths":{"@app/*":["src/*"]}}}\n',
  'node_modules/left-pad/package.json': '{"name":"left-pad","main":"index.js"}\n',
  'node_modules/left-pad/index.js': 'module.exports = 1;\n',
  'src/a.ts': "import { b } from './b';\nimport pad from 'left-pad';\nexport const a = b + pad;\n",
  'src/b.ts':
    "import { a } from '@app/a';\nimport type { T } from './types';\nexport const b = 1;\n",
  'src/types.ts': 'export type T = number;\n',
  'src/leaky.ts': "import { fixture } from '../test/fixture';\nimport fs from 'node:fs';\n",
  'src/lonely.ts': 'export const lonely = 1;\n',
  'src/broken.ts': "import { gone } from './gone';\nexport const x = gone;\n",
  'test/fixture.ts': 'export const fixture = 1;\n',
  'base.mjs': config("tsConfig: { fileName: 'tsconfig.json' }, tsPreCompilationDeps: 'specify'"),
  'extended.mjs':
    "export default { extends: './base.mjs', options: { doNotFollow: 'node_modules' } };\n",
  'collapsed.mjs': config("collapse: '^src/[^/]+', exclude: { path: 'lonely' }"),
  'cached.mjs': config(
    `cache: { folder: ${JSON.stringify(path.join(root, 'cache'))}, strategy: 'content' }`,
  ),
  'based.mjs': config(`baseDir: ${JSON.stringify(path.join(root, 'src'))}`),
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function run(spawnArguments: string[], switches: Switches): Run {
  rmSync(path.join(root, 'cache'), { recursive: true, force: true });
  const result = spawnSync(process.execPath, spawnArguments, {
    cwd: root,
    encoding: 'utf8',
    env: { ...process.env, ...switches },
    timeout: 60_000,
  });
  return { status: result.status, stdout: result.stdout, stderr: result.stderr };
}

function cliArguments({ patterns, config: file, exclude, includeOnly }: Case): string[] {
  return [
    ...cruiserNodeArguments(),
    path.join(CRUISER, 'bin', 'dependency-cruise.mjs'),
    ...patterns,
    '--config',
    path.join(root, file),
    '--output-type',
    'json',
    ...(includeOnly === undefined ? [] : ['--include-only', includeOnly]),
    ...(exclude === undefined ? [] : ['--exclude', exclude]),
  ];
}

async function bothRuns(
  request: Case,
  switches = OWN_STEPS,
): Promise<{ readonly cli: Run; readonly entry: Run }> {
  const entryRequest = {
    ...request,
    cruiser: CRUISER,
    projectRoot: root,
    config: path.join(root, request.config),
  };
  const entry = await withGraphRequestFile(entryRequest, async (requestFile) =>
    run([...cruiserNodeArguments(), GRAPH_ENTRY, requestFile], switches),
  );
  return { cli: run(cliArguments(request), switches), entry };
}

function withoutRevision(text: string): unknown {
  const report: unknown = JSON.parse(text);
  return JSON.parse(JSON.stringify(report), (key: string, value: unknown) =>
    key === 'revisionData' ? undefined : value,
  );
}

describe('graph entry', () => {
  it.each<Case>([
    { patterns: ['src', 'test'], config: 'base.mjs' },
    { patterns: ['src', 'test'], config: 'base.mjs', includeOnly: '^src', exclude: 'broken' },
    { patterns: ['src', 'test/*.ts'], config: 'extended.mjs' },
    { patterns: ['src'], config: 'collapsed.mjs' },
    { patterns: ['src', 'test'], config: 'cached.mjs' },
    { patterns: ['.'], config: 'based.mjs' },
  ])('writes the report the dependency-cruiser CLI writes for %o', async (request) => {
    const { cli, entry } = await bothRuns(request);

    expect(cli.status).toBe(0);
    expect([entry.status, entry.stderr]).toEqual([0, cli.stderr]);
    expect(withoutRevision(entry.stdout)).toEqual(withoutRevision(compactGraphText(cli.stdout)));
  });

  it("runs dependency-cruiser's own cruise when the engine switch is off", async () => {
    const { cli, entry } = await bothRuns(
      { patterns: ['src', 'test'], config: 'base.mjs' },
      CLI_FALLBACK,
    );

    expect([cli.status, entry.status, entry.stderr]).toEqual([0, 0, cli.stderr]);
    expect(withoutRevision(entry.stdout)).toEqual(withoutRevision(compactGraphText(cli.stdout)));
  });

  it('fails the way the CLI fails on an input that does not exist', async () => {
    const { cli, entry } = await bothRuns({ patterns: ['src', 'missing'], config: 'base.mjs' });

    expect(cli.status).toBe(1);
    expect(entry).toEqual({ status: 1, stdout: '', stderr: cli.stderr });
  });

  it('fails the way the CLI fails on an invalid rule set', async () => {
    const { cli, entry } = await bothRuns({ patterns: ['src'], config: 'package.json' });

    expect(cli.status).toBe(1);
    expect(entry).toEqual({ status: 1, stdout: '', stderr: cli.stderr });
  });
});

describe('graph entry as the invoked script', () => {
  const argv = process.argv;
  const exitCode = process.exitCode;

  afterEach(() => {
    process.argv = argv;
    process.exitCode = exitCode;
  });

  it('turns a request it cannot read into the exit code', async () => {
    const entry = fileURLToPath(new URL('./graph-entry.mts', import.meta.url));
    process.argv = [process.execPath, entry, path.join(root, 'no-such-request.json')];
    vi.resetModules();
    await import('./graph-entry.mts');

    expect(process.exitCode).toBe(1);
  });
});
