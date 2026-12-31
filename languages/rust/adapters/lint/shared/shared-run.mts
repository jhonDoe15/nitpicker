import { existsSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { insideFolder, isInsideDirectory } from '../../../../../shared/paths/contained-path.mts';
import { runProjectsOf } from '../../../../../shared/processes/run-projects/run-projects.mts';
import { attempt, valueOr } from '../../../../../shared/values/attempt/attempt.mts';
import { reportedInside } from '../cargo-diagnostics.mts';
import { membersUnder, treeArguments } from './built-on.mts';
import { sharedCommand } from './run-cache.mts';
import type {
  CargoPackage,
  CargoWorkspace,
  ProcessResult,
  RustContext,
} from '../../rust-types.mts';

const OWN_SETUP = ['.cargo/config.toml', '.cargo/config', 'rust-toolchain.toml', 'rust-toolchain'];

export type Invocation = {
  readonly selection: readonly string[];
  readonly execute: (command: readonly string[]) => ProcessResult;
  readonly compiles?: Compiles | undefined;
};

export type SharedInvocation = Invocation & {
  readonly blocks: Blocks;
  readonly compiles: Compiles;
};

const FAILED_UNIT = /^error: could not compile `([^`]+)` \(([^)]*)\)/u;
const UNIT_TARGET = /^(\S+)(?: "([^"]+)")?/u;
const LINKED_TARGETS = new Set(['lib', 'build script']);
const LINKED_KINDS = new Set(['lib', 'rlib', 'proc-macro', 'custom-build', 'cdylib', 'dylib']);

type Blocks = (stderr: string, stdout: string) => boolean;
type Unit = { readonly kind: string; readonly name: string };
type Explained = (stdout: string, unit: Unit) => boolean;
type Compiles = (manifestPath: string, targetKinds: readonly string[]) => boolean;

type Crate = {
  readonly name: string;
  readonly members: ReadonlySet<string>;
  readonly builtOn: ReadonlySet<string>;
  readonly explained: Explained;
};

export function blocksOf({ name: mine, members, builtOn, explained }: Crate): Blocks {
  return (stderr, stdout) => {
    const errors = stderr.split(/\r?\n/u).filter((line) => line.startsWith('error:'));
    return (
      errors.length === 0 ||
      errors.some((line) => {
        const [, name = '', target = ''] = FAILED_UNIT.exec(line) ?? [];
        if (!members.has(name)) {
          return true;
        }
        if (LINKED_TARGETS.has(target)) {
          return name === mine || builtOn.has(name);
        }
        const [, kind = '', unit = ''] = UNIT_TARGET.exec(target) ?? [];
        return name === mine && !explained(stdout, { kind, name: unit });
      })
    );
  };
}

function compiledFor(workspace: CargoWorkspace, { name: mine, builtOn }: Crate): Compiles {
  function manifestsOf(wanted: (name: string) => boolean): ReadonlySet<string> {
    const found = workspace.packages.filter(({ name }) => wanted(name));
    return new Set(found.map((each) => each.manifestPath));
  }
  const own = manifestsOf((name) => name === mine);
  const linked = manifestsOf((name) => builtOn.has(name));
  return (manifestPath, targetKinds) =>
    own.has(manifestPath) ||
    (linked.has(manifestPath) && targetKinds.some((kind) => LINKED_KINDS.has(kind)));
}

function canonical(folder: string): string {
  return valueOr(() => realpathSync(folder), path.resolve(folder));
}

function hasOwnSetup(folder: string, root: string): boolean {
  const offset = path
    .relative(root, folder)
    .split(path.sep)
    .filter((part) => part !== '');
  return offset.some((_part, depth) => {
    const between = insideFolder(root, offset.slice(0, depth + 1).join(path.sep), 'a crate');
    return OWN_SETUP.some((file) => existsSync(insideFolder(between, file, 'a setup file')));
  });
}

export function sharesSetup(folder: string, root: string): boolean {
  const [inside, workspace] = [canonical(folder), canonical(root)];
  return isInsideDirectory(workspace, inside) && !hasOwnSetup(inside, workspace);
}

function folderOf({ manifestPath }: CargoPackage): string {
  return canonical(path.dirname(manifestPath));
}

function selectedMembers(
  context: RustContext,
  workspace: CargoWorkspace,
  folders: readonly string[],
): CargoPackage[] {
  const root = canonical(workspace.workspaceRoot);
  const project = canonical(context.projectRoot);
  const live = canonical(context.liveRoot);
  const selected = new Set(folders.map(canonical));
  return workspace.packages.filter((member) => {
    const folder = folderOf(member);
    return (
      folder !== root &&
      selected.has(path.resolve(live, path.relative(project, folder))) &&
      sharesSetup(folder, root)
    );
  });
}

type CommandOf = (command: readonly string[]) => ProcessResult;

type Member = {
  readonly name: string;
  readonly names: readonly string[];
};

function explainedIn(
  { projectRoot }: RustContext,
  { workspaceRoot, packages }: CargoWorkspace,
  mine: string,
): Explained {
  const manifestPath = packages.find(({ name }) => name === mine)?.manifestPath ?? '';
  return (stdout, unit) =>
    reportedInside(stdout, { manifestPath, ...unit }, { workspaceRoot, projectRoot });
}

function sharedWith(
  { context, workspace }: { context: RustContext; workspace: CargoWorkspace },
  { name, names }: Member,
  command: CommandOf,
): SharedInvocation {
  const members = new Set(workspace.packages.map((member) => member.name));
  const tree = command(treeArguments(names));
  if (tree.status !== 0) {
    throw new Error(tree.stderr);
  }
  const crate = {
    name,
    members,
    builtOn: membersUnder(tree.stdout, name, members),
    explained: explainedIn(context, workspace, name),
  };
  return {
    selection: names.flatMap((member) => ['-p', member]),
    execute: command,
    blocks: blocksOf(crate),
    compiles: compiledFor(workspace, crate),
  };
}

function decided(context: RustContext, workspace: CargoWorkspace): SharedInvocation | undefined {
  const run = runProjectsOf(context.environment);
  if (run === undefined) {
    return undefined;
  }
  const members = selectedMembers(context, workspace, run.folders);
  const project = canonical(context.projectRoot);
  const mine = members.find((member) => folderOf(member) === project);
  if (mine === undefined || members.length < 2) {
    return undefined;
  }
  const at = { runId: run.id, cwd: workspace.workspaceRoot };
  const names = members.map(({ name }) => name).toSorted();
  return sharedWith({ context, workspace }, { name: mine.name, names }, (args) =>
    sharedCommand(context, args, at),
  );
}

export function sharedInvocation(
  context: RustContext,
  workspace: CargoWorkspace,
): SharedInvocation | undefined {
  const invocation = attempt(() => decided(context, workspace));
  return invocation.ok ? invocation.value : undefined;
}
