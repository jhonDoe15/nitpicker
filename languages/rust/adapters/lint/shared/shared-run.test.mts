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
  const stdout = selected.map((member) => `0${member} v0.1.0`).join('\n');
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
      manifestPath: path.join(folder(String(member)), 'Cargo.toml'),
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

describe('what a shared run leaves out', () => {
  it('drops what another crate of the run says about a file of this one', () => {
    const fromBase = compilerMessage({
      level: 'warning',
      code: 'dead_code',
      text: 'never used',
      spans: [{ file: 'app/src/shared.rs', line: 3 }],
      manifestPath: path.join(folder('base'), 'Cargo.toml'),
    });
    const environment = runProjectsEnvironment(names.map(folder));
    const replies = { clippy: { status: 0, stdout: fromBase, stderr: '' } };

    expect(clippy(contextOf('app', { environment, replies }).context, workspace)).toEqual([]);
  });

  it('keeps what a library that a crate builds on says, not what its tests say', () => {
    const fromBase = (kind: string, line: number) =>
      compilerMessage({
        level: 'warning',
        code: 'clippy::todo',
        text: 'todo',
        kind,
        spans: [{ file: 'app/src/shared.rs', line }],
        manifestPath: path.join(folder('base'), 'Cargo.toml'),
      });
    const stdout = [fromBase('lib', 3), fromBase('test', 4)].join('\n');
    const environment = runProjectsEnvironment(names.map(folder));
    const tree = (selected: readonly string[]) => {
      const { stdout: listing } = listed(selected);
      const below = selected.includes('app') ? '\n0app v0.1.0\n1base v0.1.0 (/work/base)' : '';
      return { status: 0, stdout: `${listing}${below}`, stderr: '' };
    };
    const replies = { clippy: { status: 0, stdout, stderr: '' }, tree };

    const found = clippy(contextOf('app', { environment, replies }).context, workspace);

    expect(found.map(({ line }) => line)).toEqual([3]);
  });

  it('checks a crate on its own when a package from a registry did not compile', () => {
    const environment = runProjectsEnvironment(names.map(folder));
    const broken = { status: 101, stdout: '', stderr: '' };
    const app = contextOf('app', {
      environment,
      replies: { clippy: failed('`serde` (lib)'), alone: broken },
    });

    expect(() => clippy(app.context, workspace)).toThrow('cargo clippy exited 101');
  });

  it('shares the run of the other crates beside a member outside the workspace folder', () => {
    const outside = { name: 'far', manifestPath: path.join(root, '..', 'far', 'Cargo.toml') };
    const wider = {
      ...workspace,
      packages: [...workspace.packages, { ...outside, edition: '2021', targets: [] }],
    };
    const folders = [...names.map(folder), path.dirname(outside.manifestPath)];
    const environment = runProjectsEnvironment(folders);
    const { context } = contextOf('app', { environment, replies: { clippy: passed } });

    expect(sharedInvocation(context, wider)?.selection).toEqual(['-p', 'app', '-p', 'base']);
  });
});

describe('the dependencies of a crate', () => {
  it('leave it to its own run when cargo cannot list them', () => {
    const environment = runProjectsEnvironment(names.map(folder));
    const tree = () => ({ status: 101, stdout: '', stderr: 'no lock file' });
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

const members = new Set(['app', 'base', 'other']);

describe('a failed test of the crate itself', () => {
  function runsAfter(spans: readonly { file: string; line: number }[]): number {
    const error = compilerMessage({
      level: 'error',
      text: 'mismatched types',
      spans,
      kind: 'test',
      name: 't',
      manifestPath: path.join(folder('app'), 'Cargo.toml'),
    });
    const stopped = { ...failed('`app` (test "t")'), stdout: error };
    const environment = runProjectsEnvironment(names.map(folder));
    const app = contextOf('app', { environment, replies: { clippy: stopped, alone: passed } });
    clippy(app.context, workspace);
    return app.calls.filter(([command]) => command === 'clippy').length;
  }

  it.each([
    ['whose error is in the project needs no second run', [{ file: 'app/tests/t.rs', line: 1 }], 1],
    ['whose error is outside the project is checked alone', [{ file: 'common/x.rs', line: 1 }], 2],
    ['that died without an error is checked alone', [], 2],
  ])('%s', (_case, spans, runs) => {
    expect(runsAfter(spans)).toBe(runs);
  });
});

describe('a failed shared run', () => {
  it.each([
    ['`other` (lib)', false],
    ['`serde` (lib)', true],
    ['`base` (bench "b")', false],
    ['`base` (lib test)', false],
    ['`base` (lib)', true],
    ['`base` (build script)', true],
    ['`app` (test "t")', false],
    ['`app` (bench "b")', false],
    ['`app` (lib)', true],
  ])('with %s failing keeps app from using it: %s', (unit, blocked) => {
    const crate = {
      name: 'app',
      members,
      builtOn: new Set(['app', 'base']),
      explained: () => true,
    };
    const blocks = blocksOf(crate);

    expect(blocks(failed(unit).stderr, '')).toBe(blocked);
  });

  it('is not used when cargo does not say which crate failed', () => {
    const crate = { name: 'app', members, builtOn: new Set(['app']), explained: () => true };
    const blocks = blocksOf(crate);

    const said = ['', 'error: failed to run custom build command'].map((text) => blocks(text, ''));

    expect(said).toEqual([true, true]);
  });
});
