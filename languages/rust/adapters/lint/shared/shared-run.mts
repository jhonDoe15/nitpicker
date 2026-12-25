import { existsSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { insideFolder } from '../../../../../shared/paths/contained-path.mts';
import { runProjectsOf } from '../../../../../shared/processes/run-projects/run-projects.mts';
import { attempt, valueOr } from '../../../../../shared/values/attempt/attempt.mts';
import { featureArguments, featuresIn, groupOf, type Features } from './feature-groups.mts';
import { onceInRun } from './run-cache.mts';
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
};

export type SharedInvocation = Invocation & { readonly blocks: Blocks };

const FAILED_UNIT = /^error: could not compile `([^`]+)` \(([^)]*)\)/u;
const LINKED_TARGETS = new Set(['lib', 'build script']);

type Blocks = (stderr: string) => boolean;

export function blocksOf(mine: string, builtOn: ReadonlySet<string>): Blocks {
  return (stderr) => {
    const errors = stderr.split(/\r?\n/u).filter((line) => line.startsWith('error:'));
    return (
      errors.length === 0 ||
      errors.some((line) => {
        const [, name = '', target = ''] = FAILED_UNIT.exec(line) ?? [];
        return name === '' || name === mine || (builtOn.has(name) && LINKED_TARGETS.has(target));
      })
    );
  };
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
      selected.has(path.resolve(live, path.relative(project, folder))) &&
      !hasOwnSetup(folder, root)
    );
  });
}

type Member = {
  readonly name: string;
  readonly names: readonly string[];
};

function groupFor(
  workspace: CargoWorkspace,
  { name, names }: Member,
  once: Invocation['execute'],
): SharedInvocation | undefined {
  const members = new Set(workspace.packages.map((member) => member.name));
  function featuresOf(selection: readonly string[]): Features {
    const tree = once(featureArguments(selection));
    if (tree.status !== 0) {
      throw new Error(tree.stderr);
    }
    return featuresIn(tree.stdout, members);
  }
  const grouped = attempt(() => ({
    group: groupOf(name, names, featuresOf),
    builtOn: new Set(featuresOf([name]).keys()),
  }));
  if (!grouped.ok || grouped.value.group.length < 2) {
    return undefined;
  }
  const { group, builtOn } = grouped.value;
  return {
    selection: group.flatMap((member) => ['-p', member]),
    execute: once,
    blocks: blocksOf(name, builtOn),
  };
}

export function sharedInvocation(
  context: RustContext,
  workspace: CargoWorkspace,
): SharedInvocation | undefined {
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
  function once(command: readonly string[]): ProcessResult {
    return onceInRun(context, command, at);
  }
  const names = members.map(({ name }) => name).toSorted();
  return groupFor(workspace, { name: mine.name, names }, once);
}
