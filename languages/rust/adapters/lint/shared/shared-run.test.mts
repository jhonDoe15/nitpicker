import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { runProjectsEnvironment } from '../../../../../shared/processes/run-projects/run-projects.mts';
import { clippy } from '../clippy-run.mts';
import { compilerMessage } from '../../test-support/cargo-messages.mts';
import type { CargoWorkspace, ProcessResult, RustContext } from '../../rust-types.mts';
import { blocksOf, sharedInvocation } from './shared-run.mts';

const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-shared-run-')));
const names = ['app', 'base', 'own'];
const folder = (name: string) => path.join(root, name);
const workspace: CargoWorkspace = {
  workspaceRoot: root,
  packages: names.map((name) => ({
    name,
    manifestPath: path.join(folder(name), 'Cargo.toml'),
    edition: '2021',
    targets: [],
  })),
};

beforeAll(() => {
  for (const name of names) {
    mkdirSync(folder(name), { recursive: true });
  }
  writeFileSync(path.join(folder('own'), 'rust-toolchain'), 'stable');
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

type Replies = {
  readonly clippy: ProcessResult;
  readonly alone?: ProcessResult;
  readonly tree?: (selected: readonly string[]) => ProcessResult;
};

function listed(selected: readonly string[]): ProcessResult {
  const stdout = selected.map((member) => `${member} v0.1.0\t`).join('\n');
  return { status: 0, stdout, stderr: '' };
}

function contextOf(
  name: string,
  { environment, replies }: { environment: NodeJS.ProcessEnv; replies: Replies },
): { context: RustContext; calls: (readonly string[])[] } {
  const calls: (readonly string[])[] = [];
  const context: RustContext = {
    projectRoot: folder(name),
    liveRoot: folder(name),
    environment,
    spawn: (_program, args) => {
      calls.push(args);
      if (args[0] === 'tree') {
        const selected = args.flatMap((arg, at) => (args[at - 1] === '-p' ? [arg] : []));
        return (replies.tree ?? listed)(selected);
      }
      return args.includes('-p') ? replies.clippy : (replies.alone ?? replies.clippy);
    },
    timeoutMs: 1000,
    targetDirectory: path.join(root, 'target'),
    snapshot: 'head',
  };
  return { context, calls };
}

const warning = [
  ['app', 1],
  ['base', 2],
]
  .map(([member, line]) =>
    compilerMessage({
      level: 'warning',
      code: 'clippy::todo',
      text: 'todo',
      spans: [{ file: `${String(member)}/src/lib.rs`, line: Number(line) }],
    }),
  )
  .join('\n');
const passed: ProcessResult = { status: 0, stdout: warning, stderr: '' };
const failed = (unit: string): ProcessResult => ({
  status: 101,
  stdout: '',
  stderr: `error: could not compile ${unit} due to 1 previous error`,
});

describe('a run over several crates of a workspace', () => {
  it('starts clippy once for them and gives each crate its own diagnostics', () => {
    const environment = runProjectsEnvironment(names.map(folder));
    const app = contextOf('app', { environment, replies: { clippy: passed } });
    const base = contextOf('base', { environment, replies: { clippy: passed } });

    const found = [app, base].map(({ context }) => clippy(context, workspace));

    expect(found.map((diagnostics) => diagnostics.map(({ line }) => line))).toEqual([[1], [2]]);
    const built = [...app.calls, ...base.calls].filter(([command]) => command === 'clippy');
    expect(built.map((args) => args.slice(1, 5))).toEqual([['-p', 'app', '-p', 'base']]);
  });

  it('checks a crate on its own when the shared run could have left it out', () => {
    const environment = runProjectsEnvironment(names.map(folder));
    const app = contextOf('app', {
      environment,
      replies: { clippy: failed('`app` (lib)'), alone: passed },
    });

    const diagnostics = clippy(app.context, workspace);

    expect(diagnostics.map(({ file }) => file)).toEqual(['src/lib.rs']);
    expect(app.calls.filter(([command]) => command === 'clippy')).toHaveLength(2);
  });

  it.each([
    ['a crate with its own toolchain', 'own', runProjectsEnvironment(names.map(folder))],
    ['a run over one crate', 'app', runProjectsEnvironment([folder('app')])],
    ['a run outside a monorepo', 'app', {}],
  ])('leaves %s to its own run', (_case, name, environment) => {
    const { context } = contextOf(name, { environment, replies: { clippy: passed } });

    expect(sharedInvocation(context, workspace)).toBeUndefined();
  });
});

describe('the features of the crates', () => {
  it.each([
    ['cargo cannot list them', () => ({ status: 101, stdout: '', stderr: 'no lock file' })],
    [
      'no other crate builds them alike',
      (selected: readonly string[]) => ({
        status: 0,
        stdout: selected.map((member) => `${member} v0.1.0\t${selected.join(',')}`).join('\n'),
        stderr: '',
      }),
    ],
  ])('leave a crate to its own run when %s', (_case, tree) => {
    const environment = runProjectsEnvironment(names.map(folder));
    const { context } = contextOf('app', { environment, replies: { clippy: passed, tree } });

    expect(sharedInvocation(context, workspace)).toBeUndefined();
  });

  it('are asked again when cargo did not finish the first time', () => {
    const environment = runProjectsEnvironment(names.map(folder));
    const stopped = () => ({ status: null, stdout: '', stderr: '' });
    const first = contextOf('app', { environment, replies: { clippy: passed, tree: stopped } });
    const second = contextOf('app', { environment, replies: { clippy: passed } });

    sharedInvocation(first.context, workspace);

    expect(sharedInvocation(second.context, workspace)?.selection).toEqual([
      '-p',
      'app',
      '-p',
      'base',
    ]);
    expect(second.calls[0]).toEqual(first.calls[0]);
  });
});

describe('a failed shared run', () => {
  it.each([
    ['`other` (lib)', false],
    ['`base` (bench "b")', false],
    ['`base` (lib test)', false],
    ['`base` (lib)', true],
    ['`base` (build script)', true],
    ['`app` (test "t")', true],
  ])('with %s failing keeps app from using it: %s', (unit, blocked) => {
    const blocks = blocksOf('app', new Set(['app', 'base']));

    expect(blocks(failed(unit).stderr)).toBe(blocked);
  });

  it('is not used when cargo does not say which crate failed', () => {
    const blocks = blocksOf('app', new Set(['app']));

    expect(['', 'error: failed to run custom build command'].map(blocks)).toEqual([true, true]);
  });
});
