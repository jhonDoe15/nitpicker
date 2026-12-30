import { spawnSync } from 'node:child_process';
import { rmSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterAll, describe, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { hostedRun } from '../oxlint-plan.mts';
import { createProject } from '../test-support/oxlint-project.mts';

const policy = (rule: string, files: string) => `export default [
  { files: [${files}], rules: { '${rule}': 'error' } },
];
`;

const first = createProject('nitpicker-hosted-plan-a-', {
  'policy.mjs': policy('no-debugger', "'src/**/*.ts'"),
  'src/a.ts': 'debugger;\n',
});
const second = createProject('nitpicker-hosted-plan-b-', {
  'policy.mjs': policy('no-console', "'lib/**/*.ts'"),
  'lib/b.ts': 'console.log(1);\n',
  'lib/c.ts': 'export const c = 1;\n',
});
const perFile = createProject('nitpicker-hosted-plan-c-', {
  'policy.mjs': policy('no-debugger', '(file) => file.endsWith(".ts")'),
  'src/d.ts': 'debugger;\n',
});

const SHIPPED_POLICY = fileURLToPath(
  new URL('../../../preset/defaults/eslint.config.mts', import.meta.url),
);
const PLANNER = fileURLToPath(new URL('../oxlint-plan.mts', import.meta.url));

const react = createProject('nitpicker-hosted-plan-react-', {
  'package.json': JSON.stringify({ name: 'web', dependencies: { react: '19.0.0' } }),
  'src/view.tsx': 'export const View = () => <div />;\n',
});
const server = createProject('nitpicker-hosted-plan-server-', {
  'package.json': JSON.stringify({ name: 'api', dependencies: { express: '5.0.0' } }),
  'src/app.ts': 'export const port = 1;\n',
});

function environmentOf(root: string, policyFile: string): Record<string, string> {
  return {
    NITPICKER_DIFF_ESLINT_POLICY_CONFIG: policyFile,
    NITPICKER_DIFF_ESLINT_PROJECT_ROOT: root,
  };
}

function plannedAlone(root: string): string {
  const result = spawnSync(process.execPath, [PLANNER, root, 'src/**/*.{ts,tsx}'], {
    cwd: root,
    env: { ...process.env, ...environmentOf(root, SHIPPED_POLICY) },
    encoding: 'utf8',
    timeout: 30_000,
  });
  return result.stdout;
}

type Planned = { readonly status: number; readonly stdout: string; readonly stderr: string };

async function planned(
  root: string,
  { policyFile = path.join(root, 'policy.mjs'), pattern = '**/*.ts' } = {},
): Promise<Planned> {
  const saved = { ...process.env };
  const cwd = process.cwd();
  Object.assign(process.env, environmentOf(root, policyFile));
  process.chdir(root);
  const stdout: string[] = [];
  const stderr: string[] = [];
  try {
    const status = await hostedRun([root, pattern], {
      stdout: { write: (text: string) => stdout.push(text) },
      stderr: { write: (text: string) => stderr.push(text) },
    });
    return { status, stdout: stdout.join(''), stderr: stderr.join('') };
  } finally {
    process.chdir(cwd);
    for (const name of Object.keys(process.env)) {
      if (!(name in saved)) {
        Reflect.deleteProperty(process.env, name);
      }
    }
    Object.assign(process.env, saved);
  }
}

function groupsOf({ stdout }: Planned): unknown {
  const plan: unknown = JSON.parse(stdout);
  return Reflect.get(Object(plan), 'groups');
}

afterAll(() => {
  for (const root of [first, second, perFile, react, server]) {
    rmSync(root, { recursive: true, force: true });
  }
});

const hasEngine = findEngine(process.env) !== undefined;

describe.skipIf(!hasEngine)('a planner process that serves several packages', () => {
  it("plans each package with that package's own policy, in any order", async () => {
    const a = await planned(first);
    const b = await planned(second);
    const again = await planned(first);
    expect([a.status, b.status, again.status]).toEqual([0, 0, 0]);
    expect(groupsOf(a)).toEqual([
      { files: ['src/a.ts'], rules: { 'no-debugger': [2] }, globals: {}, settings: {} },
    ]);
    expect(groupsOf(b)).toEqual([
      {
        files: ['lib/b.ts', 'lib/c.ts'],
        rules: { 'no-console': [2, {}] },
        globals: {},
        settings: {},
      },
    ]);
    expect(again.stdout).toBe(a.stdout);
  });

  it('plans a policy that names files with a function', async () => {
    const outcome = await planned(perFile);
    expect(groupsOf(outcome)).toEqual([
      { files: ['src/d.ts'], rules: { 'no-debugger': [2] }, globals: {}, settings: {} },
    ]);
  });

  it('plans like a planner process of its own with the shipped policy, whichever package came first', async () => {
    const shipped = { policyFile: SHIPPED_POLICY, pattern: 'src/**/*.{ts,tsx}' };
    const alone = [plannedAlone(react), plannedAlone(server)];
    const reactFirst = [await planned(react, shipped), await planned(server, shipped)];
    const serverFirst = [await planned(server, shipped), await planned(react, shipped)];
    expect(alone[0]).not.toBe(alone[1]);
    expect(reactFirst.map(({ stdout }) => stdout)).toEqual(alone);
    expect(serverFirst.map(({ stdout }) => stdout)).toEqual([alone[1], alone[0]]);
  }, 60_000);
});

describe.skipIf(!hasEngine)('the planner run as a script', () => {
  it('plans the package named on its command line', async () => {
    const written: string[] = [];
    const stdout = vi.spyOn(process.stdout, 'write').mockImplementation((text) => {
      written.push(String(text));
      return true;
    });
    const argv = process.argv;
    const cwd = process.cwd();
    for (const [name, value] of Object.entries(
      environmentOf(first, path.join(first, 'policy.mjs')),
    )) {
      vi.stubEnv(name, value);
    }
    process.argv = [argv[0] ?? '', PLANNER, first, '**/*.ts'];
    process.chdir(first);
    try {
      vi.resetModules();
      await import('../oxlint-plan.mts');
      expect(process.exitCode).toBe(0);
      expect(groupsOf({ status: 0, stdout: written.join(''), stderr: '' })).toEqual([
        { files: ['src/a.ts'], rules: { 'no-debugger': [2] }, globals: {}, settings: {} },
      ]);
    } finally {
      process.argv = argv;
      process.chdir(cwd);
      process.exitCode = undefined;
      stdout.mockRestore();
      vi.unstubAllEnvs();
    }
  });
});
