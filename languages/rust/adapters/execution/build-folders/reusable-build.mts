import path from 'node:path';
import { attempt } from '../../../../../shared/values/attempt/attempt.mts';
import { fieldOf, listOf, parseJson } from '../../../../../shared/values/readers.mts';
import { execute } from '../cargo-process.mts';
import { readWorkspace } from '../cargo-metadata.mts';
import { inWorkspaceBuild } from '../target-directory.mts';
import { sharedCommand } from '../../lint/shared/run-cache.mts';
import { sharesSetup } from '../../lint/shared/shared-run.mts';
import { runProjectsOf } from '../../../../../shared/processes/run-projects/run-projects.mts';
import type { ProcessResult, RustContext } from '../../rust-types.mts';

const RESOLVED_PACKAGES = ['cargo', 'metadata', '--format-version', '1'];

function onlyMembersHavePaths(metadata: unknown): boolean {
  const members = new Set(listOf(fieldOf(metadata, 'workspace_members')));
  return listOf(fieldOf(metadata, 'packages')).every(
    (entry) => typeof fieldOf(entry, 'source') === 'string' || members.has(fieldOf(entry, 'id')),
  );
}

function onceForTheRun(context: RustContext): ProcessResult | undefined {
  const run = runProjectsOf(context.environment);
  if (run === undefined) {
    return undefined;
  }
  const workspace = readWorkspace(context);
  const { workspaceRoot: cwd } = workspace;
  return sharesSetup(context.projectRoot, cwd)
    ? sharedCommand(inWorkspaceBuild(context, workspace, 'checks'), RESOLVED_PACKAGES, {
        runId: run.id,
        cwd,
      })
    : undefined;
}

/**
 * Whether a checkout of the project can build in the folder of an earlier one. Not when it builds on
 * a package by path that is no workspace member: neither clippy's arguments nor `cargo llvm-cov
 * clean` reach that one, so cargo would take the build of another checkout for fresh, or keep one
 * more copy of it for each checkout.
 */
export function canReuseBuild(context: RustContext): boolean {
  if (path.relative(context.liveRoot, context.projectRoot) === '') {
    return true;
  }
  const read = attempt(() => {
    const { status, stdout } = onceForTheRun(context) ?? execute(context, RESOLVED_PACKAGES);
    return status === 0 && onlyMembersHavePaths(parseJson(stdout));
  });
  return read.ok && read.value;
}
