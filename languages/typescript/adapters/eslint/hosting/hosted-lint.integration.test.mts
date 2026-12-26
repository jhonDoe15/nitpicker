import { execFile, spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { createInterface } from 'node:readline';
import { Readable } from 'node:stream';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import { afterAll, describe, expect, it } from 'vitest';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';
import { headPolicyEnvironment } from '../../../../../shared/head-policy.mts';
import type { NitpickerConfig } from '../../../../../shared/values/config-types.mts';
import type { ResolvedHeadPolicy } from '../../dependency-graph/typed/head-policy-views.mts';
import { resolveHeadPolicy } from '../../../preset/head-policy.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { applyLayout, configuredAnalyzers } from '../../../preset/diff/configured-analyzers.mts';

type Package = {
  readonly root: string;
  readonly policy: ResolvedHeadPolicy;
  readonly policyFile: string;
};
type Invocation = { readonly args: readonly string[]; readonly env: NodeJS.ProcessEnv };

const HOST_SCRIPT = fileURLToPath(
  new URL('../../../../../core/diff/execution/processes/analyzer-host.mts', import.meta.url),
);
const CARRIED = ['eslint-errors', 'eslint-logging', 'eslint-module-effects'];
const created: string[] = [];

afterAll(() => {
  for (const root of created.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function createPackage(config: NitpickerConfig, files: Readonly<Record<string, string>>): Package {
  const temporaryRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-diff-'));
  created.push(temporaryRoot);
  const root = path.join(temporaryRoot, 'base');
  for (const [relativePath, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, relativePath)), { recursive: true });
    writeFileSync(path.join(root, relativePath), text);
  }
  const policy = resolveHeadPolicy(config);
  const policyFile = path.join(temporaryRoot, 'policy.json');
  writeFileSync(policyFile, `${JSON.stringify(policy)}\n`);
  return { root, policy, policyFile };
}

function invocationOf({ root, policy, policyFile }: Package): Invocation {
  const request = {
    projectRoot: root,
    policyRoot: PACKAGE_ROOT,
    toolRoot: PACKAGE_ROOT,
    liveProjectRoot: PACKAGE_ROOT,
    snapshot: 'head',
    carried: CARRIED,
  };
  const lint = applyLayout(configuredAnalyzers({}), policy, {}).find(
    (analyzer) => analyzer.name === 'eslint-lint',
  );
  const invocation: unknown = lint?.createInvocation(request);
  if (fieldOf(invocation, 'launch') !== 'hosted') {
    throw new TypeError('eslint-lint is not launched in a host');
  }
  const args = fieldOf(invocation, 'args');
  if (!Array.isArray(args)) {
    throw new TypeError('eslint-lint has no arguments');
  }
  return {
    args: args.map(String),
    env: { ...process.env, ...headPolicyEnvironment(policyFile) },
  };
}

function findingsOf(stdout: string): unknown {
  return stdout
    .split('\n')
    .filter((line) => line.trim() !== '')
    .flatMap((line) => listOf(fieldOf(JSON.parse(line), 'findings')));
}

async function lintedAlone({ args, env }: Invocation): Promise<unknown> {
  const { stdout } = await promisify(execFile)(process.execPath, args, {
    cwd: PACKAGE_ROOT,
    env,
    timeout: 120_000,
  });
  return findingsOf(stdout);
}

const SUCCESS_STATUS = /^\{"status":0,"megabytes":\d+\}$/u;

function statusKind(line: string): string {
  return SUCCESS_STATUS.test(line) ? 'ok' : line;
}

async function lintedInOneHost(invocations: readonly Invocation[]): Promise<unknown[]> {
  const host = spawn(process.execPath, [HOST_SCRIPT], {
    cwd: PACKAGE_ROOT,
    stdio: ['pipe', 'ignore', 'pipe', 'pipe'],
  });
  const requests = host.stdin;
  if (requests === null) {
    throw new Error('the analyzer host has no input');
  }
  const statusStream = host.stdio[3];
  if (!(statusStream instanceof Readable)) {
    throw new TypeError('the analyzer host has no status output');
  }
  const statuses = createInterface({ input: statusStream })[Symbol.asyncIterator]();
  const outputs = mkdtempSync(path.join(tmpdir(), 'nitpicker-hosted-lint-'));
  created.push(outputs);
  const linted: unknown[] = [];
  const statusLines: string[] = [];
  const diagnostics: string[] = [];
  for (const [index, { args, env }] of invocations.entries()) {
    const stdoutFile = path.join(outputs, `${String(index)}.out`);
    const stderrFile = `${stdoutFile}.stderr`;
    writeFileSync(stdoutFile, '');
    writeFileSync(stderrFile, '');
    const request = { script: args[0], args: args.slice(1), cwd: PACKAGE_ROOT, env };
    requests.write(`${JSON.stringify({ ...request, stdoutFile, stderrFile })}\n`);
    const status = await statuses.next();
    statusLines.push(statusKind(String(status.value)));
    diagnostics.push(readFileSync(stderrFile, 'utf8'));
    linted.push(findingsOf(readFileSync(stdoutFile, 'utf8')));
  }
  requests.end();
  await once(host, 'close');
  expect(statusLines, diagnostics.join('\n')).toEqual(invocations.map(() => 'ok'));
  return linted;
}

const ANY = 'export function pass(value: any): any {\n  return value;\n}\n';
const CONSOLE = "export function log(): void {\n  console.log('x');\n}\n";

function customPackage(): Package {
  return createPackage({ layout: { sourceRoots: ['lib'] } }, { 'lib/a.ts': ANY, 'src/b.ts': ANY });
}

function plainPackage(): Package {
  return createPackage(
    { exclude: ['src/skip/**'] },
    { 'src/c.ts': CONSOLE, 'src/d.ts': ANY, 'src/skip/e.ts': ANY },
  );
}

describe('the lint runner in an analyzer host', () => {
  it('lints each package with its own policy, as a process of its own would', async () => {
    const custom = customPackage();
    const plain = plainPackage();
    const [hosted, ...alone] = await Promise.all([
      lintedInOneHost([custom, plain, custom].map(invocationOf)),
      lintedAlone(invocationOf(customPackage())),
      lintedAlone(invocationOf(plainPackage())),
    ]);
    expect(alone[0]).not.toEqual(alone[1]);
    expect(hosted).toEqual([...alone, alone[0]]);
  }, 180_000);
});
