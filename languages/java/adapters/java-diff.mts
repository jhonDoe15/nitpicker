import path from 'node:path';
import {
  testFailuresOf,
  unknownOnBaseFor,
} from '../../../core/diff/comparison/base-red/unknown-base.mts';
import { compareFindings } from '../../../core/diff/comparison/compare.mts';
import { parseAnalyzerReportKeepingValid } from '../../../core/diff/comparison/schema/invalid-findings.mts';
import { resolveComparison } from '../../../core/diff/git/repository/git.mts';
import { readChangedLines } from '../../../core/diff/git/patches/changed-lines.mts';
import { readRemovesTests } from '../../../core/diff/git/patches/test-removal.mts';
import { readRenameMap } from '../../../core/diff/git/patches/project-moves.mts';
import { withTemporaryWorktree } from '../../../core/diff/git/repository/worktree.mts';
import { applyFindingPolicy } from '../../../shared/findings/finding-policy.mts';
import { javaRouteRule } from './java-policy.mts';
import { withoutFollowedImports } from './imports/followed-imports.mts';
import { withoutGeneratedSources } from './generated/generated-sources.mts';
import { collapseGeneratedFloods } from './generated/generated-flood.mts';
import { withoutOverlaps } from './overlaps/static-overlaps.mts';
import { withJavaColumns } from './reporting/columns/java-columns.mts';
import { withoutSkippedTools } from './reporting/skips/skipped-tools.mts';
import { sourceTextReader } from './reporting/function-locator.mts';
import { withTestsFailures } from './red-base/tests-failed.mts';
import { isJavaTouchedRule } from '../catalog/touched-rules.mts';
import { withProjectSourceRules } from './regexes/regex-defects.mts';
import { mutationPlanOf } from '../builds/change-scope/mutation-plan.mts';
import {
  notAffectedFindings,
  withChangedFiles,
} from '../builds/change-scope/affected/changed-files.mts';
import { buildFindings } from './collect/build-findings.mts';
import { withoutDuplicateIdentities } from './collect/duplicate-identities.mts';
import {
  type JavaPolicy,
  callUntyped,
  findingsOf,
  trackedFindingsOf,
} from './typed/java-values.mts';
import type { JavaReport, JavaRunOptions } from './typed/java-run-options.mts';
import type { TrackedFinding } from '../../../core/diff/comparison/model/finding-types.mts';
import { fieldOf, fieldsOf, textOf } from '../../../shared/values/readers.mts';

type Comparison = { readonly mergeBaseSha: string; readonly headSha: string };
type SnapshotRequest = {
  readonly repositoryRoot: string;
  readonly projectRelativePath: string;
  readonly comparison: Comparison;
  readonly options: JavaRunOptions;
  readonly policy: JavaPolicy | undefined;
  readonly warn: (message: string) => void;
};
type ComparedSnapshots = {
  readonly notes: readonly TrackedFinding[];
  readonly baseFindings: readonly TrackedFinding[];
  readonly headFindings: readonly TrackedFinding[];
};
type DiffRange = Comparison & {
  readonly repositoryRoot: string;
  readonly projectRelativePath: string;
};
type Outcome = {
  readonly newFindings: readonly TrackedFinding[];
  readonly [field: string]: unknown;
};
type EnforcedOutcome = Outcome & {
  readonly newEnforceable: TrackedFinding[];
  readonly failed: boolean;
};
type JavaDiffRequest = JavaRunOptions & {
  readonly repositoryRoot: string;
  readonly projectRelativePath?: string;
  readonly requestedBaseRef?: string | undefined;
};

export function collectJavaFindings(
  root: string,
  options: JavaRunOptions = {},
): readonly TrackedFinding[] {
  return collectJavaReport(root, options).findings;
}

export function collectJavaReport(
  root: string,
  options: JavaRunOptions = {},
): {
  readonly findings: readonly TrackedFinding[];
  readonly imports: unknown;
  readonly runNotes?: JavaReport['runNotes'];
} {
  const projectRoot = path.resolve(root);
  const plan = mutationPlanOf(projectRoot, withChangedFiles(options, projectRoot));
  const built = buildFindings(projectRoot, plan.options);
  const { findings: collected, imports, testsFailures, notAffected } = built;
  const findings = [
    ...plan.findings(collected),
    ...notAffectedFindings(notAffected, options.policy),
  ];
  const preset = options.policy?.preset ?? 'java';
  const readSource = sourceTextReader(projectRoot);
  const columns: unknown = withJavaColumns(findings, {
    projectRoot,
    policy: options.policy,
    readSource,
  });
  const report: unknown = parseAnalyzerReportKeepingValid({ findings: columns }, preset);
  const parsed = findingsOf(fieldOf(report, 'findings'));
  const policed = callUntyped(
    applyFindingPolicy,
    withoutFollowedImports(
      withProjectSourceRules(
        collapseGeneratedFloods(findingsOf(withoutGeneratedSources(parsed, projectRoot))),
        projectRoot,
      ),
      options.policy?.conventions,
      readSource,
    ),
    { ...options.policy, inventoryTool: preset, routeRule: javaRouteRule },
    options.resolveOverlaps ??
      ((reported: readonly TrackedFinding[]) => withoutOverlaps(reported, { readSource })),
  );
  const snapshot = options.policy?.snapshot === 'base' ? 'base' : 'head';
  return {
    findings: withTestsFailures(trackedFindingsOf(policed), {
      preset,
      failures: testsFailures,
      snapshot,
    }),
    imports,
    runNotes: built.runNotes,
  };
}

function snapshotsOf(value: unknown): ComparedSnapshots {
  return {
    notes: trackedFindingsOf(fieldOf(value, 'notes')),
    baseFindings: trackedFindingsOf(fieldOf(value, 'baseFindings')),
    headFindings: trackedFindingsOf(fieldOf(value, 'headFindings')),
  };
}

function collectBothSnapshots({
  repositoryRoot,
  projectRelativePath,
  comparison,
  options,
  policy,
  warn,
}: SnapshotRequest): ComparedSnapshots {
  const head = { commitSha: comparison.headSha, warn };
  const snapshots: unknown = withTemporaryWorktree(
    repositoryRoot,
    head,
    (headWorktree: string): unknown => {
      const policyRoot = path.join(headWorktree, projectRelativePath);
      function collectIn(
        worktreeRoot: string,
        snapshot: string,
        extra: JavaPolicy = {},
      ): readonly TrackedFinding[] {
        return collectJavaFindings(path.join(worktreeRoot, projectRelativePath), {
          ...options,
          policy: { ...policy, snapshot, policyRoot, ...extra },
        });
      }
      const compared: unknown = withTemporaryWorktree(
        repositoryRoot,
        { commitSha: comparison.mergeBaseSha, warn },
        (baseWorktree: string): ComparedSnapshots => {
          const collectedBase = collectIn(baseWorktree, 'base');
          const headFindings = collectIn(headWorktree, 'head', {
            baselineRoot: path.join(baseWorktree, projectRelativePath),
          });
          const notes = trackedFindingsOf(testFailuresOf({ findings: collectedBase }));
          return skippedToolsLeftOut({
            notes,
            baseFindings: collectedBase.filter((finding) => !notes.includes(finding)),
            headFindings,
          });
        },
      );
      return compared;
    },
  );
  return snapshotsOf(snapshots);
}

function skippedToolsLeftOut(snapshots: ComparedSnapshots): ComparedSnapshots {
  const kept = callUntyped(withoutSkippedTools, snapshots);
  return {
    notes: snapshots.notes,
    baseFindings: trackedFindingsOf(fieldOf(kept, 'baseFindings')),
    headFindings: trackedFindingsOf(fieldOf(kept, 'headFindings')),
  };
}

function withEnforceable(outcome: Outcome): EnforcedOutcome {
  const newEnforceable = outcome.newFindings.filter(
    (finding) => finding.classification === 'enforceable',
  );
  const failed =
    newEnforceable.length > 0 ||
    outcome.newFindings.some((finding) => finding.classification === 'tool-error');
  return { ...outcome, newEnforceable, failed };
}

function compareSnapshots(
  range: DiffRange,
  { notes, baseFindings, headFindings }: ComparedSnapshots,
  warn: (message: string) => void,
): Readonly<Record<string, unknown>> {
  const testsRemoved = readRemovesTests(range);
  const touchedCode = {
    changedLines: readChangedLines(range),
    isStrictRule: isJavaTouchedRule,
    testsRemoved,
  };
  return fieldsOf(
    compareFindings({
      baseFindings: withoutDuplicateIdentities(baseFindings, 'base', warn),
      headFindings: withoutDuplicateIdentities(headFindings, 'head', warn),
      baseToHeadRenames: readRenameMap(range),
      touchedCode,
      unknownOnBase: unknownOnBaseFor(notes, touchedCode),
    }),
  );
}

export function runJavaDiff({
  repositoryRoot,
  projectRelativePath = '.',
  requestedBaseRef,
  gradle,
  maven,
  spawn,
  initScript,
  policy,
}: JavaDiffRequest): EnforcedOutcome {
  const resolved: unknown = resolveComparison(repositoryRoot, String(requestedBaseRef));
  const comparison = {
    ...fieldsOf(resolved),
    mergeBaseSha: textOf(fieldOf(resolved, 'mergeBaseSha')),
    headSha: textOf(fieldOf(resolved, 'headSha')),
  };
  const warnings: string[] = [];
  const snapshots = collectBothSnapshots({
    repositoryRoot,
    projectRelativePath,
    comparison,
    options: { gradle, maven, spawn, initScript },
    policy,
    warn: (message) => warnings.push(message),
  });
  const range = {
    repositoryRoot,
    mergeBaseSha: comparison.mergeBaseSha,
    headSha: comparison.headSha,
    projectRelativePath,
  };
  const result = compareSnapshots(range, snapshots, (message) => warnings.push(message));
  return withEnforceable({
    comparison,
    ...result,
    newFindings: trackedFindingsOf(result['newFindings']),
    notes: snapshots.notes,
    warnings,
  });
}
