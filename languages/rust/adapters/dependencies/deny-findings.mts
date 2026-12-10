import path from 'node:path';
import { CARGO_DENY_TOOL } from '../../catalog/rust-config.mts';
import { projectRelative } from '../execution/project-paths.mts';
import { readLockedPackages, readManifestDependencies } from './manifest-lines.mts';
import type { DenyDiagnostic } from './cargo-deny.mts';
import type { CargoWorkspace, FindingRow } from '../rust-types.mts';

type Crate = DenyDiagnostic['crates'][number];
type Place = { readonly path: string; readonly line?: number | undefined };
type Snapshot = {
  readonly projectRoot: string;
  readonly snapshot: string;
  readonly baselineRoot?: string | undefined;
};

const LOCK_FILE = 'Cargo.lock';
const REPORTED_SEVERITIES = new Set(['error', 'warning']);
const PER_VERSION_CODES = new Set(['yanked']);

function crateText({ name, version }: Crate): string {
  return version === '' ? name : `${name} ${version}`;
}

function isAdvisory(diagnostic: DenyDiagnostic): boolean {
  return diagnostic.advisory !== undefined || PER_VERSION_CODES.has(diagnostic.code);
}

function adviceOf(diagnostic: DenyDiagnostic): string {
  const crates = diagnostic.crates.map(crateText).join(', ');
  if (diagnostic.advisory !== undefined) {
    return `${crates}: ${diagnostic.message} (${diagnostic.advisory}). Update it to a version the advisory does not cover, or replace it.`;
  }
  if (diagnostic.code === 'yanked') {
    return `${crates} is yanked from its registry. Update it to a version that is not yanked.`;
  }
  if (diagnostic.code === 'duplicate') {
    return `${diagnostic.message}: ${crates}. Bring the crates that need it onto one version.`;
  }
  if (diagnostic.code === 'source-not-allowed') {
    return `${crates} comes from a source the cargo-deny config does not allow: ${diagnostic.message}. Depend on a published release.`;
  }
  return `${diagnostic.message}: ${crates}.`;
}

function lockedVersions(workspace: CargoWorkspace, name: string): number {
  const lock = readLockedPackages(path.join(workspace.workspaceRoot, LOCK_FILE));
  return [...lock.keys()].filter((key) => key.startsWith(`${name}@`)).length;
}

function manifestPlace(
  projectRoot: string,
  workspace: CargoWorkspace,
  crate: Crate,
): Place | undefined {
  if (lockedVersions(workspace, crate.name) > 1) {
    return undefined;
  }
  for (const { manifestPath } of workspace.packages) {
    const relative = projectRelative(projectRoot, manifestPath);
    const declared = [...readManifestDependencies(manifestPath).values()].find(
      (entry) => entry.crate === crate.name,
    );
    if (relative !== undefined && declared !== undefined) {
      return { path: relative, line: declared.line };
    }
  }
  return undefined;
}

function lockPlace(projectRoot: string, workspace: CargoWorkspace, crate: Crate): Place {
  const lock = path.join(workspace.workspaceRoot, LOCK_FILE);
  const relative = projectRelative(projectRoot, lock);
  if (relative === undefined) {
    return { path: '.' };
  }
  return { path: relative, line: readLockedPackages(lock).get(`${crate.name}@${crate.version}`) };
}

function placeOf(projectRoot: string, workspace: CargoWorkspace, crate: Crate | undefined): Place {
  if (crate === undefined) {
    return { path: '.' };
  }
  return manifestPlace(projectRoot, workspace, crate) ?? lockPlace(projectRoot, workspace, crate);
}

function baseLockOf(snapshot: Snapshot, workspace: CargoWorkspace): string | undefined {
  if (snapshot.snapshot !== 'head' || snapshot.baselineRoot === undefined) {
    return undefined;
  }
  const relative = path.relative(
    snapshot.projectRoot,
    path.join(workspace.workspaceRoot, LOCK_FILE),
  );
  return path.join(snapshot.baselineRoot, relative);
}

function inBase(
  diagnostic: DenyDiagnostic,
  base: ReadonlyMap<string, number> | undefined,
): boolean {
  return (
    base !== undefined &&
    isAdvisory(diagnostic) &&
    diagnostic.crates.length > 0 &&
    diagnostic.crates.every(({ name, version }) => base.has(`${name}@${version}`))
  );
}

function identityOf(diagnostic: DenyDiagnostic): string {
  const names = [
    ...new Set(
      diagnostic.crates.map(({ name, version }) =>
        isAdvisory(diagnostic) && version !== '' ? `${name}@${version}` : name,
      ),
    ),
  ].toSorted();
  return [diagnostic.code, diagnostic.advisory ?? '', ...names].join(':');
}

/**
 * Findings of cargo-deny: an advisory, a yanked crate, a banned or duplicated crate, a source or a
 * license the config does not allow. Each sits on the Cargo.toml line that declares the crate, or
 * on its Cargo.lock entry when it comes in through another crate. In a head run, an advisory on a
 * crate version the base already locked is kept for the record but does not fail the change: the
 * advisory was published since, and the change did not bring the crate in.
 */
export function denyFindings(
  diagnostics: readonly DenyDiagnostic[],
  { snapshot, workspace }: { snapshot: Snapshot; workspace: CargoWorkspace },
): FindingRow[] {
  const baseLock = baseLockOf(snapshot, workspace);
  const base = baseLock === undefined ? undefined : readLockedPackages(baseLock);
  return diagnostics
    .filter(({ severity }) => REPORTED_SEVERITIES.has(severity))
    .map((diagnostic) => {
      const place = placeOf(snapshot.projectRoot, workspace, diagnostic.crates[0]);
      const legacy = inBase(diagnostic, base);
      const advice = adviceOf(diagnostic);
      return {
        tool: CARGO_DENY_TOOL,
        rule: diagnostic.code,
        path: place.path,
        identity: identityOf(diagnostic),
        message: legacy ? `Already locked in the base, before this advisory: ${advice}` : advice,
        classification: diagnostic.severity === 'error' && !legacy ? 'enforceable' : 'descriptive',
        ...(place.line === undefined ? {} : { location: { line: place.line } }),
      };
    });
}
