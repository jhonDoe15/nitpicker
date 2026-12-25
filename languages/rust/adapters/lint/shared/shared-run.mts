import { existsSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { runProjectsOf } from '../../../../../shared/processes/run-projects/run-projects.mts';
import { attempt, valueOr } from '../../../../../shared/values/attempt/attempt.mts';
import { featureArguments, featuresIn, groupOf } from './feature-groups.mts';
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
  if (path.relative(root, folder) === '') {
    return false;
  }
  return (
    OWN_SETUP.some((file) => existsSync(path.join(folder, file))) ||
    hasOwnSetup(path.dirname(folder), root)
  );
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
  const once = (command: readonly string[]) =>
    onceInRun(context, command, { runId: run.id, cwd: workspace.workspaceRoot });
  const names = new Set(workspace.packages.map(({ name }) => name));
  const featuresOf = (selection: readonly string[]) => {
    const tree = once(featureArguments(selection));
    if (tree.status !== 0) {
      throw new Error(tree.stderr);
    }
    return featuresIn(tree.stdout, names);
  };
  const grouped = attempt(() => ({
    group: groupOf(mine.name, members.map(({ name }) => name).toSorted(), featuresOf),
    builtOn: new Set(featuresOf([mine.name]).keys()),
  }));
  if (!grouped.ok || grouped.value.group.length < 2) {
    return undefined;
  }
  const { group, builtOn } = grouped.value;
  return {
    selection: group.flatMap((name) => ['-p', name]),
    execute: once,
    blocks: blocksOf(mine.name, builtOn),
  };
}
