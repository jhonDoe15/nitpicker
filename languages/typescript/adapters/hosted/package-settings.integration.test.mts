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

function fixture(base: string, dir: string) {
  const root = path.join(base, dir);
  mkdirSync(path.join(root, 'src'), { recursive: true });
  writeFileSync(
    path.join(root, 'policy.json'),
    JSON.stringify({ layout: { sourceRoots: [dir] }, exclude: dir === 'other' ? ['src/**'] : [] }),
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

async function findings(root: string, kind: string, environment: NodeJS.ProcessEnv) {
  const pretty = kind === 'prettier';
  const script = checkoutModulePath(
    path.join(
      tool,
      'languages/typescript/adapters',
      pretty ? 'static-checks-runner.mjs' : 'quality-areas-runner.mjs',
    ),
  );
  const args = [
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
    ...(pretty
      ? [
          '--config',
          'languages/typescript/preset/defaults/.prettierrc.json',
          '--ignore-path',
          'languages/typescript/preset/defaults/.prettierignore',
          '--pattern',
          'src/**/*.ts',
        ]
      : [
          '--snapshot',
          'head',
          '--legacy-inventory',
          'sites.json',
          '--baseline-root',
          path.join(root, 'prior'),
        ]),
  ];
  const report = await executeAnalyzerTask({
    ...task(kind),
    timeoutMs: 30000,
    invocation: {
      command: process.execPath,
      args,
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

it('reads each package layout and exclusions again for all six shared checks', async () => {
  const directory = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-diff-')));
  const hosts = await startRunHosts({}, { checks: 'parallel' });
  try {
    expect(hosts.environment['NITPICKER_RUN_HOSTS']).toEqual(expect.any(String));
    const base = path.join(directory, 'head');
    const checked = fixture(base, 'src');
    const excluded = fixture(base, 'other');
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
  } finally {
    await hosts.close();
    rmSync(directory, { recursive: true, force: true });
  }
}, 90000);
