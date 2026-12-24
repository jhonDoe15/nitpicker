import { existsSync } from 'node:fs';
import nodeModule from 'node:module';
import os from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { RUN_ALONE_STATUS } from '../../../../../../../shared/processes/run-hosts/run-host-client.mts';
import { scratchTrees } from '../../../../../../../shared/test-support/scratch-trees.mts';
import { KNIP_JSON_REPORTER_VARIABLE, KNIP_REPORT_FILE_VARIABLE } from '../../knip-reporter.mts';
import { hostedRun } from '../knip-runs.mts';
import { SPENT_HOST_STATUS } from './process-marks.mts';

const tree = scratchTrees('knip-hosted-run-');

const KEPT = 0;
const FAILED = 1;

const LOADER = [
  'module.exports = (folder, options) => {',
  '  const load = (file) => import(file);',
  '  return Object.assign(() => undefined, { import: load, options: { ...options, folder } });',
  '};',
  '',
].join('\n');

const FAKE_KNIP = {
  'dist/util/create-options.js': [
    "import path from 'node:path';",
    'export async function createOptions() {',
    "  return { cwd: process.cwd(), config: path.join(process.cwd(), 'tool.cjs') };",
    '}',
    '',
  ].join('\n'),
  'dist/run.js': [
    "import path from 'node:path';",
    "import 'helper';",
    "import { jiti } from './util/jiti.js';",
    'export async function run({ cwd, config }) {',
    '  const { default: tool } = await jiti.import(config);',
    '  const folders = tool.folders ?? [];',
    '  const includedWorkspaceDirs = [cwd, ...folders.map((folder) => path.join(cwd, folder))];',
    '  return { results: { includedWorkspaceDirs } };',
    '}',
    '',
  ].join('\n'),
  'dist/util/resolve.js': 'export function clearResolverCache() {}\n',
  'dist/util/jiti.js': [
    "import { createRequire } from 'node:module';",
    "export const jiti = createRequire(import.meta.url)('jiti')('', { alias: {} });",
    '',
  ].join('\n'),
  'dist/typescript/resolve-module-names.js': 'export function clearModuleResolutionCaches() {}\n',
  'dist/reporters/json.js': "export default () => { process.stdout.write('{}'); };\n",
  'package.json': '{"name":"knip","type":"module"}',
  'node_modules/jiti/package.json': '{"name":"jiti","main":"lib/jiti.cjs"}',
  'node_modules/jiti/lib/jiti.cjs': LOADER,
  'node_modules/helper/package.json': '{"name":"helper","type":"module","main":"index.js"}',
  'node_modules/helper/index.js': "import '../../linked/index.js';\n",
  'linked/index.js': 'export {};\n',
};

type Files = Readonly<Record<string, string>>;

type Request = { readonly status: number; readonly hasReport: boolean; readonly printed: string };

function fakeKnip(files: Files = {}): string {
  return path.join(tree({ ...FAKE_KNIP, ...files }), 'dist');
}

function repository(files: Files): string {
  return tree({ 'package.json': '{"name":"app"}', ...files });
}

async function requested(dist: string, folder: string): Promise<Request> {
  const printed: string[] = [];
  vi.spyOn(process, 'cwd').mockReturnValue(folder);
  vi.spyOn(process.stderr, 'write').mockImplementation((chunk: unknown) => {
    printed.push(String(chunk));
    return true;
  });
  vi.stubEnv(KNIP_REPORT_FILE_VARIABLE, '');
  vi.stubEnv(KNIP_JSON_REPORTER_VARIABLE, path.join(dist, 'reporters/json.js'));
  const runs = tree({ 'config.json': '{}' });
  const report = path.join(runs, 'report.json');
  const status = await hostedRun([dist, path.join(runs, 'config.json'), report]);
  return { status, hasReport: existsSync(report), printed: printed.join('') };
}

async function statusAfter(files: Files, folder = ''): Promise<number> {
  const root = repository(files);
  const { status, printed } = await requested(fakeKnip(), path.join(root, folder));
  expect(printed).toBe('');
  return status;
}

describe('a request to a shared host', () => {
  const argv = process.argv;

  afterEach(() => {
    vi.unstubAllEnvs();
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it('keeps the host, its arguments and its modules after an ordinary config', async () => {
    const root = repository({
      'tool.cjs': "require('./part.cjs');\nmodule.exports = {};\n",
      'part.cjs': "require('node:os');\nmodule.exports = {};\n",
    });
    const dist = fakeKnip();
    const { cache } = nodeModule.createRequire(import.meta.url);
    const first = await requested(dist, root);
    const second = await requested(dist, root);
    expect([first, second]).toEqual([
      { status: KEPT, hasReport: true, printed: '' },
      { status: KEPT, hasReport: true, printed: '' },
    ]);
    expect(process.argv).toBe(argv);
    expect(Object.keys(cache).filter((file) => file.startsWith(root))).toEqual([]);
  });

  it.each([
    ['an ES module the config requires', "require('./shared.mjs');"],
    ['an ES module the config imports', "import('./shared.mjs');"],
    ['an ES module without a file', "import('data:text/javascript,export default 1');"],
    ['a file the config imports', "import('./shared.cjs');"],
    ['a changed global', 'globalThis.knipHostedRunLeak = {};'],
    ['a patched built-in module', "require('node:os').knipHostedRunLeak = {};"],
    ['a handler of errors', "process.on('unhandledRejection', () => undefined);"],
  ])('ends the host after %s', async (_, line) => {
    vi.stubGlobal('knipHostedRunLeak', undefined);
    const handlers = process.listeners('unhandledRejection');
    const files = { 'shared.mjs': 'export default 1;\n', 'shared.cjs': 'module.exports = 1;\n' };
    const config = `const loaded = ${line.replace(/;$/u, '')};\nmodule.exports = Promise.resolve(loaded).then(() => ({}));\n`;
    const status = await statusAfter({ ...files, 'tool.cjs': config });
    process.removeAllListeners('unhandledRejection');
    for (const handler of handlers) {
      process.on('unhandledRejection', handler);
    }
    Reflect.deleteProperty(os, 'knipHostedRunLeak');
    expect(status).toBe(SPENT_HOST_STATUS);
  });

  it('keeps the host after a config that imports vite and what vite imports', async () => {
    const status = await statusAfter({
      'tool.cjs': "module.exports = import('vite').then(() => ({}));\n",
      'node_modules/vite/package.json': '{"name":"vite","type":"module","main":"index.js"}',
      'node_modules/vite/index.js': "import 'bundler';\n",
      'node_modules/bundler/package.json': '{"name":"bundler","type":"module","main":"index.js"}',
      'node_modules/bundler/index.js': 'export default 1;\n',
    });
    expect(status).toBe(KEPT);
  });

  it('puts the stack trace hook back', async () => {
    const before: unknown = Reflect.get(Error, 'prepareStackTrace');
    const config = 'Error.prepareStackTrace = () => 1;\nmodule.exports = {};\n';
    expect(await statusAfter({ 'tool.cjs': config })).toBe(KEPT);
    expect(Reflect.get(Error, 'prepareStackTrace')).toBe(before);
  });

  it('sends back a package whose folder an earlier request read', async () => {
    const root = repository({
      'tool.cjs': "module.exports = { folders: ['one', 'two'] };\n",
      'one/package.json': '{"name":"one"}',
      'one/tool.cjs': 'module.exports = {};\n',
      'two/package.json': '{"name":"two"}',
      'two/tool.cjs': 'module.exports = {};\n',
    });
    const dist = fakeKnip();
    const statuses: number[] = [];
    for (const folder of ['one', '', 'two']) {
      const { status } = await requested(dist, path.join(root, folder));
      statuses.push(status);
    }
    expect(statuses).toEqual([KEPT, RUN_ALONE_STATUS, RUN_ALONE_STATUS]);
  });

  it('fails when a sent-back package also changed the process', async () => {
    const root = repository({
      'tool.cjs': "import('./shared.mjs');\nmodule.exports = { folders: ['one'] };\n",
      'shared.mjs': 'export default 1;\n',
      'one/package.json': '{"name":"one"}',
      'one/tool.cjs': 'module.exports = {};\n',
    });
    const dist = fakeKnip();
    await requested(dist, path.join(root, 'one'));
    expect((await requested(dist, root)).status).toBe(FAILED);
  });

  it('prints why knip failed', async () => {
    const root = repository({ 'tool.cjs': "throw new Error('broken tool');\n" });
    const { status, hasReport, printed } = await requested(fakeKnip(), root);
    expect([status, hasReport]).toEqual([FAILED, false]);
    expect(printed.split('\n', 1)).toEqual(['Error: broken tool']);
  });

  it.each([
    ['a loader function', 'module.exports = 1;\n', "knip's jiti does not export a function"],
    [
      'a loader with import',
      'module.exports = () => () => undefined;\n',
      'knip has no config loader of the expected shape',
    ],
  ])('says so when knip lost %s', async (_, loader, message) => {
    const dist = fakeKnip({
      'node_modules/jiti/lib/jiti.cjs': loader,
      'dist/util/jiti.js':
        'export const jiti = Object.assign(() => 1, { import: 1, options: {} });\n',
    });
    const { status, printed } = await requested(dist, repository({}));
    expect(status).toBe(FAILED);
    expect(printed.split('\n', 1)).toEqual([`TypeError: ${message}`]);
  });

  it('sends every package back on a Node.js without module hooks', async () => {
    const hooks = nodeModule.registerHooks;
    Reflect.set(nodeModule, 'registerHooks', undefined);
    try {
      expect(await statusAfter({ 'tool.cjs': 'module.exports = {};\n' })).toBe(RUN_ALONE_STATUS);
    } finally {
      Reflect.set(nodeModule, 'registerHooks', hooks);
    }
  });
});
