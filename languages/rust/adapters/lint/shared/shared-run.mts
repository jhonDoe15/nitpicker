import { existsSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { insideFolder, isInsideDirectory } from '../../../../../shared/paths/contained-path.mts';
import { runProjectsOf } from '../../../../../shared/processes/run-projects/run-projects.mts';
import { attempt, valueOr } from '../../../../../shared/values/attempt/attempt.mts';
import {
  featureArguments,
  featuresIn,
  groupOf,
  type Alone,
  type Features,
} from './feature-groups.mts';
import { localFeatures, localPathsMatch } from './local-features.mts';
import { sharedCommand, type SharedCommand } from './run-cache.mts';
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
const LINKED_TARGETS = new Set(['lib', 'build script']);
const LINKED_KINDS = new Set(['lib', 'rlib', 'proc-macro', 'custom-build', 'cdylib', 'dylib']);

type Blocks = (stderr: string) => boolean;
type Compiles = (manifestPath: string, targetKinds: readonly string[]) => boolean;

type Crate = {
  readonly name: string;
  readonly members: ReadonlySet<string>;
  readonly builtOn: ReadonlySet<string>;
};

export function blocksOf({ name: mine, members, builtOn }: Crate): Blocks {
  return (stderr) => {
    const errors = stderr.split(/\r?\n/u).filter((line) => line.startsWith('error:'));
    return (
      errors.length === 0 ||
      errors.some((line) => {
        const [, name = '', target = ''] = FAILED_UNIT.exec(line) ?? [];
        return (
          !members.has(name) || name === mine || (builtOn.has(name) && LINKED_TARGETS.has(target))
        );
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
  const offset = path.relative(root, folder).split(path.sep);
  return offset.some((_part, depth) => {
    const between = insideFolder(root, offset.slice(0, depth + 1).join(path.sep), 'a crate');
    return OWN_SETUP.some((file) => existsSync(insideFolder(between, file, 'a setup file')));
  });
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
      isInsideDirectory(root, folder) &&
      selected.has(path.resolve(live, path.relative(project, folder))) &&
      !hasOwnSetup(folder, root)
    );
  });
}

type Member = {
  readonly name: string;
  readonly names: readonly string[];
};

type CommandOf = (command: readonly string[]) => SharedCommand;

function checkedFeatures(tree: ProcessResult, members: ReadonlySet<string>): Features {
  if (tree.status !== 0) {
    throw new Error(tree.stderr);
  }
  return featuresIn(tree.stdout, members);
}

function individualFeatures(
  names: readonly string[],
  members: ReadonlySet<string>,
  command: CommandOf,
): Alone[] {
  const pending = names.map((name) => {
    const tree = command(featureArguments([name]));
    const result = tree.tryNow();
    const features = result === undefined ? undefined : checkedFeatures(result, members);
    return { name, tree, features };
  });
  return pending.map(({ name, tree, features }) => ({
    name,
    features: features ?? checkedFeatures(tree.wait(), members),
  }));
}

function verifiedFeatures(
  workspace: CargoWorkspace,
  { names, members }: { readonly names: readonly string[]; readonly members: ReadonlySet<string> },
  command: CommandOf,
): readonly Alone[] | undefined {
  const local = localFeatures(workspace, names);
  if (local === undefined) {
    return undefined;
  }
  const tree = command(featureArguments(names)).wait();
  if (tree.status !== 0 || !localPathsMatch(workspace, tree.stdout)) {
    return undefined;
  }
  const actual = featuresIn(tree.stdout, members);
  return actual.size === local.together.size &&
    [...local.together].every(([key, value]) => actual.get(key) === value)
    ? local.alone
    : undefined;
}

function groupFor(
  workspace: CargoWorkspace,
  { name, names }: Member,
  command: CommandOf,
): SharedInvocation | undefined {
  const members = new Set(workspace.packages.map((member) => member.name));
  function query(selection: readonly string[]) {
    return checkedFeatures(command(featureArguments(selection)).wait(), members);
  }
  const local = verifiedFeatures(workspace, { names, members }, command);
  const alone = local ?? individualFeatures(names, members, command);
  const group = groupOf(name, alone, local === undefined ? query : undefined);
  const mine = alone.find((crate) => crate.name === name);
  if (group.length < 2 || mine === undefined) {
    return undefined;
  }
  const crate = { name, members, builtOn: new Set(mine.features.keys()) };
  return {
    selection: group.flatMap((member) => ['-p', member]),
    execute: (args) => command(args).wait(),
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
  return groupFor(workspace, { name: mine.name, names }, (args) =>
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
