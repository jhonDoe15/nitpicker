import type { SpawnSyncReturns } from 'node:child_process';
import { mkdirSync, symlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';
import { PACKAGE_ROOT } from '../../../../core/tooling/tool-resolution.mts';
import { HEAD_POLICY_ENV } from '../../../../shared/head-policy.mts';
import { hostedRun } from '../../adapters/quality-areas-runner.mts';
import { expandMetricFindings } from '../../../../shared/report-output/metric-groups.mts';
import { fieldOf, listOf, parseJson } from '../../../../shared/values/readers.mts';
import { useTemporaryProjects } from '../test-support/temporary-projects.mts';
import {
  assertSuccessful,
  cruise,
  graphTsconfigFrom,
  internalEdges,
  isGraph,
  parseGraph,
  projectImports,
} from './cruise.mts';

const { emptyProject } = useTemporaryProjects('nitpicker-diff-', { resolveSymlinks: true });

afterEach(() => {
  vi.unstubAllEnvs();
});

function projectWith(files: Readonly<Record<string, string>>): string {
  const root = path.join(emptyProject(), 'head');
  writeFiles(root, files);
  return root;
}

async function coupling(projectRoot: string): Promise<unknown> {
  const written: string[] = [];
  const output = { write: (text: string) => written.push(text) };
  const status = await hostedRun(
    [
      ...['--analyzer-name', 'coupling', '--kind', 'coupling'],
      ...['--project-root', projectRoot, '--policy-root', PACKAGE_ROOT],
      ...['--tool-root', PACKAGE_ROOT, '--snapshot', 'head'],
    ],
    { stdout: output, stderr: output },
    process.env,
  );
  expect(status, written.join('')).toBe(0);
  return parseJson(written.join(''));
}

describe('project imports from the dependency graph', () => {
  it('keeps resolved edges between project source files and leaves packages and tests out', () => {
    const graph = {
      modules: [
        {
          source: './src/a/x.ts',
          dependencies: [
            { resolved: 'src/b/y.ts' },
            { resolved: 'node_modules/zod/index.js' },
            { resolved: 'src/a/x.test.ts' },
            { module: 'fs', coreModule: true },
          ],
        },
        { source: 'src/b/y.ts', dependencies: [] },
        { source: 'src/a/x.test.ts', dependencies: [{ resolved: 'src/a/x.ts' }] },
      ],
    };

    expect(projectImports(graph, (file) => !file.endsWith('.test.ts'))).toEqual([
      { from: 'src/a/x.ts', to: 'src/b/y.ts' },
    ]);
  });

  it('publishes folder imports from the coupling analyzer only when co-change history is on', async () => {
    const projectRoot = projectWith({
      'package.json': '{"name":"p","type":"module"}\n',
      'src/billing/invoice.ts':
        "import { total } from '../invoicing/ledger.js';\nexport const invoice = (): number => total();\n",
      'src/invoicing/ledger.ts': 'export function total(): number {\n  return 1;\n}\n',
    });
    const policyFile = path.join(path.dirname(projectRoot), 'policy.json');

    writeFileSync(policyFile, JSON.stringify({ history: { coChange: true } }));
    vi.stubEnv(HEAD_POLICY_ENV, policyFile);
    const enabled = await coupling(projectRoot);
    writeFileSync(policyFile, JSON.stringify({}));
    const disabled = await coupling(projectRoot);

    expect(fieldOf(enabled, 'moduleImports')).toEqual([
      { from: 'src/billing/invoice.ts', to: 'src/invoicing' },
    ]);
    expect(disabled).not.toHaveProperty('moduleImports');
    expect(fieldOf(disabled, 'findings')).toEqual(fieldOf(enabled, 'findings'));
  });

  it('follows package-name imports of workspace packages to their source files', async () => {
    const projectRoot = projectWith({
      'package.json': '{"name":"r","type":"module","private":true,"workspaces":["packages/*"]}\n',
      'packages/invoicing/package.json': '{"name":"@acme/invoicing","main":"src/index.ts"}\n',
      'packages/invoicing/src/index.ts': 'export const total = (): number => 1;\n',
      'packages/ledger/package.json':
        '{"name":"@acme/ledger","exports":{".":{"import":"./dist/esm/index.js"}}}\n',
      'packages/ledger/src/index.ts': 'export const sum = (): number => 1;\n',
      'packages/tax/package.json': '{"name":"@acme/tax","main":"bundle/tax.cjs"}\n',
      'packages/tax/src/rates.ts': 'export const rate = (): number => 1;\n',
      'packages/billing/package.json': '{"name":"@acme/billing"}\n',
      'packages/billing/src/invoice.ts': [
        "import { total } from '@acme/invoicing';",
        "import { sum } from '@acme/ledger';",
        "import { rate } from '@acme/tax';",
        "import { refund } from './refunds/refund.js';",
        'export const invoice = (): number => total() + sum() + rate() + refund();',
        '',
      ].join('\n'),
      'packages/billing/src/refunds/refund.ts': 'export const refund = (): number => 1;\n',
    });
    mkdirSync(path.join(projectRoot, 'node_modules/@acme'), { recursive: true });
    for (const name of ['invoicing', 'ledger', 'tax']) {
      symlinkSync(`../../packages/${name}`, path.join(projectRoot, `node_modules/@acme/${name}`));
    }
    const policyFile = path.join(path.dirname(projectRoot), 'policy.json');
    writeFileSync(
      policyFile,
      JSON.stringify({ history: { coChange: true }, layout: { sourceRoots: ['packages'] } }),
    );
    vi.stubEnv(HEAD_POLICY_ENV, policyFile);

    const moduleImports = fieldOf(await coupling(projectRoot), 'moduleImports');

    expect(moduleImports).toEqual([
      { from: 'packages/billing/src/invoice.ts', package: 'packages/tax' },
      { from: 'packages/billing/src/invoice.ts', to: 'packages/billing/src/refunds' },
      { from: 'packages/billing/src/invoice.ts', to: 'packages/invoicing/src' },
      { from: 'packages/billing/src/invoice.ts', to: 'packages/ledger/src' },
    ]);
  });

  it('follows the paths a package inherits from the folder of the tsconfig that states them', async () => {
    const projectRoot = projectWith({
      'config/tsconfig.base.json': JSON.stringify({
        compilerOptions: {
          types: [],
          lib: ['ES2022'],
          paths: { '@money/*': ['../src/money/*'] },
        },
      }),
      'package.json': '{"name":"p","type":"module"}\n',
      'tsconfig.json': '{"extends":"./config/tsconfig.base.json","include":["src"]}\n',
      'src/billing/invoice.ts':
        "import { total } from '@money/ledger';\nexport const invoice = (): number => total();\n",
      'src/money/ledger.ts': 'export function total(): number {\n  return 1;\n}\n',
    });
    const policyFile = path.join(path.dirname(projectRoot), 'policy.json');
    writeFileSync(policyFile, JSON.stringify({ history: { coChange: true } }));
    vi.stubEnv(HEAD_POLICY_ENV, policyFile);

    const moduleImports = fieldOf(await coupling(projectRoot), 'moduleImports');

    expect(moduleImports).toEqual([{ from: 'src/billing/invoice.ts', to: 'src/money' }]);
  });

  it('counts an import naming the .ts file as runtime when tsconfig rewrites import extensions', async () => {
    const projectRoot = projectWith({
      'package.json': '{"name":"p","type":"module"}\n',
      'tsconfig.json': JSON.stringify({
        compilerOptions: {
          module: 'NodeNext',
          moduleResolution: 'NodeNext',
          allowImportingTsExtensions: true,
          rewriteRelativeImportExtensions: true,
          noEmit: true,
          types: [],
          lib: ['ES2022'],
        },
      }),
      'src/billing/invoice.ts':
        "import { total } from '../invoicing/ledger.ts';\nexport const invoice = (): number => total();\n",
      'src/invoicing/ledger.ts': 'export function total(): number {\n  return 1;\n}\n',
    });
    const policyFile = path.join(path.dirname(projectRoot), 'policy.json');
    writeFileSync(policyFile, JSON.stringify({}));
    vi.stubEnv(HEAD_POLICY_ENV, policyFile);

    const report = await coupling(projectRoot);
    const findings = expandMetricFindings(listOf(fieldOf(report, 'findings')));

    const fanIn = findings.find(
      (finding) =>
        fieldOf(finding, 'path') === 'src/invoicing/ledger.ts' &&
        fieldOf(fieldOf(finding, 'metric'), 'name') === 'runtimeFanIn',
    );

    expect(fieldOf(fieldOf(fanIn, 'metric'), 'value')).toBe(1);
  });
});

describe('dependency graph helpers', () => {
  const finished = (
    status: number,
    { stdout = '', stderr = '' }: { stdout?: string; stderr?: string } = {},
  ): SpawnSyncReturns<string> => ({
    pid: 1,
    output: [null, stdout, stderr],
    stdout,
    stderr,
    status,
    signal: null,
  });

  it('refuses a graph transform when the layout has none for the policy tsconfig', () => {
    expect(() => graphTsconfigFrom(undefined)).toThrow(
      new TypeError(
        'No layout transform for languages/typescript/preset/defaults/tsconfig.quality.json',
      ),
    );
  });

  it('cruises nothing without running dependency-cruiser', () => {
    expect(cruise([])).toEqual({ modules: [] });
  });

  it('accepts a finished run, and reports a failed one with its stderr or else its stdout', () => {
    expect(() => {
      assertSuccessful(finished(0));
    }).not.toThrow();
    expect(() => {
      assertSuccessful(finished(3, { stderr: 'bad\n' }));
    }).toThrow(new Error('dependency-cruiser failed with exit 3:\nbad\n'));
    expect(() => {
      assertSuccessful(finished(4, { stdout: 'out\n' }));
    }).toThrow(new Error('dependency-cruiser failed with exit 4:\nout\n'));
  });

  it('rethrows the error of a run that could not start', () => {
    const missing = { ...finished(0), error: new Error('spawn /nonexistent ENOENT') };
    expect(() => {
      assertSuccessful(missing);
    }).toThrow(missing.error);
  });

  it('parses a report only when it is JSON with a modules array', () => {
    expect(parseGraph('{"modules":[]}')).toEqual({ modules: [] });
    expect(() => parseGraph('not json')).toThrow('dependency-cruiser did not produce valid JSON');
    expect(() => parseGraph('{}')).toThrow(
      new TypeError('dependency-cruiser report is missing its modules array'),
    );
    expect([undefined, 'text', {}, { modules: 1 }, { modules: [] }].map(isGraph)).toEqual([
      false,
      false,
      false,
      false,
      true,
    ]);
  });

  it('records one edge per internal import and lets a runtime import win over a type-only one', () => {
    const graph = {
      modules: [
        {
          source: './src/a.ts',
          dependencies: [
            { resolved: 'src/b.ts', dependencyTypes: ['type-only'] },
            { resolved: 'src/b.ts' },
            { resolved: 'src/c.ts', preCompilationOnly: true },
            { resolved: 'src/c.ts', dependencyTypes: ['type-only'] },
            { resolved: 'src/missing.ts' },
            { resolved: 'lib/outside.ts' },
            { module: 'node:fs' },
          ],
        },
        { source: 'src/b.ts' },
        { source: 'src/c.ts', dependencies: [] },
        { source: 'lib/outside.ts', dependencies: [{ resolved: 'src/b.ts' }] },
      ],
    };
    expect(internalEdges(graph, 'src/')).toEqual([
      { source: 'src/a.ts', target: 'src/b.ts', kind: 'runtime' },
      { source: 'src/a.ts', target: 'src/c.ts', kind: 'type-only' },
    ]);
    expect(() => internalEdges({ modules: 1 }, 'src')).toThrow(
      new TypeError('Expected a dependency-cruiser graph with a modules array'),
    );
  });

  it('lists no imports for a project module without a dependency list', () => {
    const graph = { modules: [{ source: 'src/a.ts' }, { source: 'src/b.ts', dependencies: [] }] };
    expect(projectImports(graph, () => true)).toEqual([]);
  });
});
