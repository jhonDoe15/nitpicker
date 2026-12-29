import { expect, it, vi } from 'vitest';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { mkdtempSync, mkdirSync, readFileSync, writeFileSync, rmSync, realpathSync } from 'node:fs';
import { startRunHosts } from '../../../../core/projects/run/execution/run-hosts/run-hosts.mts';
import { executeAnalyzerTask } from '../../../../core/diff/execution/process.mts';
import { SHARE_CHECKS } from '../../../../core/diff/execution/processes/packages/package-host.mts';
import { task } from '../../../../core/diff/execution/test-support/analyzer-task.mts';
import { PACKAGE_ROOT as tool } from '../../../../core/tooling/tool-resolution.mts';
import { checkoutModulePath } from '../../../../shared/paths/checkout-module.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import {
  PROCESS_LOG_VARIABLE,
  withPreload,
} from '../../../../shared/processes/process-log/process-log.mts';

type FixtureOptions = {
  readonly codeDir?: string;
  readonly sourceRoots?: readonly string[];
  readonly exclude?: readonly string[];
  readonly preset?: 'javascript';
};

function fixture(
  base: string,
  dir: string,
  { codeDir = 'src', sourceRoots = [dir], exclude = [], preset }: FixtureOptions = {},
) {
  const root = path.join(base, dir);
  const ext = preset === 'javascript' ? 'js' : 'ts';
  mkdirSync(path.join(root, codeDir, 'billing'), { recursive: true });
  mkdirSync(path.join(root, codeDir, 'orders'), { recursive: true });
  writeFileSync(
    path.join(root, 'policy.json'),
    JSON.stringify({
      ...(preset === undefined ? {} : { preset }),
      layout: { sourceRoots },
      exclude,
    }),
  );
  writeFileSync(
    path.join(root, 'package.json'),
    `{"name":"sample","main":"${codeDir}/index.${ext}"}`,
  );
  writeFileSync(
    path.join(root, codeDir, `index.${ext}`),
    preset === 'javascript'
      ? '/** @param {string} x */\nexport function greet(x) { return x; }\nexport const bad = greet(4);\n'
      : 'export const a:any= 4\nexport const bad: string = 4;\n',
  );
  writeFileSync(path.join(root, codeDir, `unused.${ext}`), 'export const unused = 1;\n');
  writeFileSync(path.join(root, codeDir, `billing/charge.${ext}`), 'export const charge = 1;\n');
  writeFileSync(
    path.join(root, codeDir, `billing/index.${ext}`),
    "export { charge } from './charge';\n",
  );
  writeFileSync(
    path.join(root, codeDir, `orders/run.${ext}`),
    "import { charge } from '../billing/charge';\nexport const order = charge;\n",
  );
  writeFileSync(
    path.join(root, codeDir, `index.test.${ext}`),
    preset === 'javascript'
      ? "import { greet } from './index'; test('x', () => expect(greet('a')).toBe('a'));\n"
      : "import {a} from './index'; test('x',()=>expect(a).toBe(4));\n",
  );
  mkdirSync(path.join(root, 'prior'));
  writeFileSync(
    path.join(root, 'sites.json'),
    JSON.stringify({
      sites: [{ file: `${codeDir}/index.${ext}`, rule: 'r', source: 's', count: 1 }],
    }),
  );
  const copied = `export function openOrders(orders, limit) {
  const open = orders.filter((order) => order.state === 'open' && !order.archived);
  const sorted = open.toSorted((left, right) => right.total - left.total);
  const shown = sorted.slice(0, limit).map((order) => ({ id: order.id, total: order.total }));
  const total = shown.reduce((sum, order) => sum + order.total, 0);
  console.info('orders', shown.length, total);
  return { shown, total, more: sorted.length > limit };
}
`;
  for (const file of ['first', 'second'])
    writeFileSync(path.join(root, codeDir, `${file}.${ext}`), copied);

  return root;
}

function runnerArgs(root: string, kind: string, sourceRoot: string): string[] {
  if (kind === 'entry-points') {
    const script = checkoutModulePath(
      path.join(tool, 'languages/typescript/adapters/entry-points-runner.mjs'),
    );
    return [
      script,
      '--project-root',
      root,
      '--policy-root',
      tool,
      '--tool-root',
      tool,
      '--source-root',
      sourceRoot,
    ];
  }
  const isStatic = kind === 'prettier' || kind === 'typecheck';
  const script = checkoutModulePath(
    path.join(
      tool,
      'languages/typescript/adapters',
      isStatic ? 'static-checks-runner.mjs' : 'quality-areas-runner.mjs',
    ),
  );
  const specific =
    kind === 'prettier'
      ? [
          '--config',
          'languages/typescript/preset/defaults/.prettierrc.json',
          '--ignore-path',
          'languages/typescript/preset/defaults/.prettierignore',
          '--pattern',
          'src/**/*.ts',
        ]
      : kind === 'typecheck'
        ? ['--config', 'languages/typescript/preset/defaults/tsconfig.quality.json']
        : [
            '--snapshot',
            'head',
            '--legacy-inventory',
            'sites.json',
            '--baseline-root',
            path.join(root, 'prior'),
          ];
  return [
    script,
    '--kind',
    kind,
    '--analyzer-name',
    kind,
    '--project-root',
    root,
    '--live-project-root',
    root,
    '--tool-root',
    tool,
    '--policy-root',
    tool,
    ...specific,
  ];
}

async function findings(
  root: string,
  kind: string,
  environment: NodeJS.ProcessEnv,
  sourceRoot = 'src',
) {
  const report = await executeAnalyzerTask({
    ...task(kind),
    timeoutMs: 30000,
    invocation: {
      command: process.execPath,
      args: runnerArgs(root, kind, sourceRoot),
      cwd: tool,
      launch: 'hosted',
      env: {
        ...process.env,
        ...environment,
        NITPICKER_POLICY: path.join(root, 'policy.json'),
        NITPICKER_ENGINE: 'off',
      },
    },
  });
  return report.findings;
}

it('reads each package layout and exclusions again for all eight shared checks', async () => {
  const directory = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-diff-')));
  const processLog = path.join(directory, 'processes.jsonl');
  const hosts = await startRunHosts({}, { checks: 'single' });
  const env = {
    ...hosts.environment,
    [PROCESS_LOG_VARIABLE]: processLog,
    NODE_OPTIONS: withPreload(process.env['NODE_OPTIONS']),
  };
  let closed = false;
  try {
    expect(hosts.environment['NITPICKER_RUN_HOSTS']).toBeTruthy();
    expect(hosts.environment[SHARE_CHECKS]).toBe('1');
    const base = path.join(directory, 'head');
    const checked = fixture(base, 'src');
    const excluded = fixture(base, 'other', { exclude: ['src/**'] });
    const masked = fixture(base, 'masked', {
      sourceRoots: ['src'],
      exclude: ['src/orders/**'],
    });
    const javascript = fixture(base, 'lib', { codeDir: 'lib', preset: 'javascript' });
    const baseline = new Map<string, unknown>();
    for (const kind of [
      'prettier',
      'typecheck',
      'entry-points',
      'coding-standards',
      'duplicates',
      'test-runtime',
      'coupling',
      'dead-code',
    ]) {
      const first = await findings(checked, kind, env);
      baseline.set(kind, first);
      expect(first.length, kind).toBeGreaterThan(0);
      expect(
        await findings(excluded, kind, env, kind === 'entry-points' ? 'other' : 'src'),
        kind,
      ).toEqual([]);
      expect(await findings(checked, kind, env), kind).toEqual(first);
    }
    expect(await findings(masked, 'entry-points', env, 'src')).toEqual([]);
    expect(await findings(checked, 'entry-points', env, 'src')).toEqual(
      baseline.get('entry-points'),
    );
    const jsTypecheck = await findings(javascript, 'typecheck', env);
    const jsEntryPoints = await findings(javascript, 'entry-points', env, 'lib');
    expect(jsTypecheck.some((finding) => fieldOf(finding, 'rule') === 'TS2345')).toBe(true);
    expect(jsEntryPoints).toHaveLength(1);
    expect(await findings(checked, 'typecheck', env)).toEqual(baseline.get('typecheck'));
    expect(await findings(checked, 'entry-points', env, 'src')).toEqual(
      baseline.get('entry-points'),
    );
    await hosts.close();
    closed = true;
    await vi.waitFor(
      () => {
        const hostEntries = readFileSync(processLog, 'utf8')
          .split('\n')
          .filter((line) => line !== '')
          .map((line): unknown => JSON.parse(line))
          .filter((entry) => String(fieldOf(entry, 'script')).endsWith('analyzer-host.mts'));
        expect(hostEntries.some((entry) => Number(fieldOf(entry, 'tasks')) >= 20)).toBe(true);
      },
      { timeout: 5000 },
    );
  } finally {
    if (!closed) {
      await hosts.close();
    }
    rmSync(directory, { recursive: true, force: true });
  }
}, 90000);
