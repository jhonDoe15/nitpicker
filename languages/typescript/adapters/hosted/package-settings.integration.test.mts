import { expect, it } from 'vitest';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { isDeepStrictEqual } from 'node:util';
import { mkdtempSync, mkdirSync, writeFileSync, rmSync, realpathSync } from 'node:fs';
import { startRunHosts } from '../../../../core/projects/run/execution/run-hosts/run-hosts.mts';
import { executeAnalyzerTask } from '../../../../core/diff/execution/process.mts';
import { task } from '../../../../core/diff/execution/test-support/analyzer-task.mts';
import { PACKAGE_ROOT as tool } from '../../../../core/tooling/tool-resolution.mts';
import { checkoutModulePath } from '../../../../shared/paths/checkout-module.mts';

function fixture(base: string, dir: string, extraPolicy: Readonly<Record<string, unknown>> = {}) {
  const root = path.join(base, dir);
  mkdirSync(path.join(root, 'src'), { recursive: true });
  writeFileSync(
    path.join(root, 'policy.json'),
    JSON.stringify({
      layout: { sourceRoots: [dir] },
      exclude: dir === 'other' ? ['src/**'] : [],
      ...extraPolicy,
    }),
  );
  writeFileSync(path.join(root, 'package.json'), '{"name":"sample","main":"src/index.ts"}');
  writeFileSync(path.join(root, 'src/index.ts'), 'export const a:any= 4\n');
  writeFileSync(path.join(root, 'src/unused.ts'), 'export const unused = 1;\n');
  writeFileSync(
    path.join(root, 'src/index.test.ts'),
    "import {a} from './index'; test('x',()=>expect(a).toBe(4));\n",
  );
  mkdirSync(path.join(root, 'prior'));
  writeFileSync(
    path.join(root, 'sites.json'),
    JSON.stringify({ sites: [{ file: 'src/index.ts', rule: 'r', source: 's', count: 1 }] }),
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
    writeFileSync(path.join(root, 'src', `${file}.ts`), copied);

  return root;
}

function entryPointsFixture(
  base: string,
  dir: string,
  extraPolicy: Readonly<Record<string, unknown>> = {},
) {
  const root = path.join(base, dir);
  mkdirSync(path.join(root, 'src/orders'), { recursive: true });
  mkdirSync(path.join(root, 'src/billing'), { recursive: true });
  writeFileSync(
    path.join(root, 'policy.json'),
    JSON.stringify({
      layout: { sourceRoots: [dir] },
      exclude: dir === 'other' ? ['src/**'] : [],
      ...extraPolicy,
    }),
  );
  writeFileSync(path.join(root, 'package.json'), '{"name":"sample"}');
  writeFileSync(path.join(root, 'src/orders/internal.ts'), 'export const total = 1;\n');
  writeFileSync(path.join(root, 'src/orders/index.ts'), "export { total } from './internal';\n");
  writeFileSync(
    path.join(root, 'src/billing/use.ts'),
    "import { total } from '../orders/internal';\nexport const bill = total;\n",
  );
  return root;
}

function adapterArgs(root: string, kind: string, sourceRoot = 'src'): string[] {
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
  const staticCheck = kind === 'prettier' || kind === 'typecheck';
  const script = checkoutModulePath(
    path.join(
      tool,
      'languages/typescript/adapters',
      staticCheck ? 'static-checks-runner.mjs' : 'quality-areas-runner.mjs',
    ),
  );
  const extra =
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
    ...extra,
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
      args: adapterArgs(root, kind, sourceRoot),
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

const REPORTED_RULES = {
  prettier: ['prettier/prettier'],
  'coding-standards': ['baseline-expansion'],
  duplicates: ['duplicate-clone', 'duplicate-clone-size'],
  'test-runtime': ['test-runtime', 'category-count'],
  coupling: ['coupling', 'module-coupling', 'package-coupling'],
  'dead-code': ['files'],
};

it('reads each package layout, exclusions, strictness and exceptions again for all eight shared checks', async () => {
  const directory = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-diff-')));
  const hosts = await startRunHosts({}, { checks: 'single' });
  try {
    expect(hosts.environment['NITPICKER_RUN_HOSTS']).toMatch(/^.+$/u);
    const base = path.join(directory, 'head');
    const checked = fixture(base, 'src');
    const excluded = fixture(base, 'other');
    const relaxedTypecheck = fixture(base, 'relaxed', {
      layout: { sourceRoots: ['src'] },
      exclude: [],
      tools: {
        typescript: {
          precedence: ['project'],
          projectConfig: { compilerOptions: { noImplicitAny: false } },
        },
      },
    });
    const outcomes: unknown[] = [];
    for (const kind of Object.keys(REPORTED_RULES)) {
      const first = await findings(checked, kind, hosts.environment);
      const elsewhere = await findings(excluded, kind, hosts.environment);
      const again = await findings(checked, kind, hosts.environment);
      const rules = [...new Set(first.map((finding) => fieldOf(finding, 'rule')))];
      outcomes.push({ kind, rules, elsewhere, unchanged: isDeepStrictEqual(again, first) });
    }
    expect(outcomes).toEqual(
      Object.entries(REPORTED_RULES).map(([kind, rules]) => ({
        kind,
        rules,
        elsewhere: [],
        unchanged: true,
      })),
    );
    const strict = await findings(checked, 'typecheck', hosts.environment);
    expect(strict.map((finding) => fieldOf(finding, 'rule'))).toContain('TS7006');
    expect(await findings(excluded, 'typecheck', hosts.environment)).toEqual([]);
    expect(await findings(checked, 'typecheck', hosts.environment)).toEqual(strict);
    const relaxed = await findings(relaxedTypecheck, 'typecheck', hosts.environment);
    expect(relaxed.map((finding) => fieldOf(finding, 'rule'))).not.toContain('TS7006');
    expect(await findings(checked, 'typecheck', hosts.environment)).toEqual(strict);

    const entryBase = path.join(base, 'entry-points');
    const entryChecked = entryPointsFixture(entryBase, 'src');
    const entryExcluded = entryPointsFixture(entryBase, 'excluded', {
      layout: { sourceRoots: ['src'] },
      exclude: ['src/billing/**'],
    });
    const entryExcepted = entryPointsFixture(entryBase, 'excepted', {
      layout: { sourceRoots: ['src'] },
      exclude: [],
      exceptions: [
        {
          rule: 'public-alternative-bypass',
          paths: ['src/billing/use.ts'],
          reason: 'allowed in this package',
        },
      ],
    });
    const entryFindings = await findings(entryChecked, 'entry-points', hosts.environment, 'src');
    expect(entryFindings.map((finding) => fieldOf(finding, 'rule'))).toEqual([
      'public-alternative-bypass',
    ]);
    expect(
      await findings(entryExcluded, 'entry-points', hosts.environment, 'src'),
      'entry-points excluded',
    ).toEqual([]);
    expect(
      await findings(entryExcepted, 'entry-points', hosts.environment, 'src'),
      'entry-points excepted',
    ).toEqual([]);
    expect(
      await findings(entryChecked, 'entry-points', hosts.environment, 'src'),
      'entry-points repeated',
    ).toEqual(entryFindings);
  } finally {
    await hosts.close();
    rmSync(directory, { recursive: true, force: true });
  }
}, 90000);
