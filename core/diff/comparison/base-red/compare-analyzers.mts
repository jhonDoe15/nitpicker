import { messageOf } from '../../../../shared/values/readers.mts';
import { compareFindings } from '../compare.mts';
import type { TouchedCode } from '../model/finding-types.mts';
import type { Moves, MoveFields } from '../moved-names/declared/move-types.mts';
import {
  analyzerMetadata as metadataOf,
  analyzerName as nameOf,
} from '../../reporting/report-model.mts';
import {
  COMPILE_FAILED_SKIPPED_RULE,
  TESTS_UNMEASURED_RULES,
  TOOL_SKIPPED_RULE,
  RULE_CRASHED_RULE,
} from '../../../../shared/rules/finding-parts.mts';
import { withoutAnsi } from '../../../../shared/messages/terminal/terminal-text.mts';
import { baseFailuresOf, baseNoteOf, redBaseAnalyzers } from './unknown-base.mts';
import { removalNotes } from './removal-notes.mts';
import {
  unknownOnBaseOf,
  withoutHeadUnmeasured,
  withoutUnmeasuredMutants,
} from './unknown-findings.mts';
import { isComparable } from './comparable.mts';
import { baseOnlyCrashes } from './crashed-base.mts';
import { type MetadataMap, mergeMetadata } from '../../execution/report/analyzer-metadata.mts';
import type { AnalyzerReport, Finding, ReportEntry } from '../../../../shared/values/findings.mts';
import { appendAll } from '../../../../shared/lists/lists.mts';

export type ComparisonRun = {
  readonly reports: ReadonlyMap<string, AnalyzerReport>;
  readonly timings: ReadonlyMap<string, number | undefined>;
  readonly skipped?: ReadonlyMap<string, unknown> | undefined;
  readonly toolErrors: readonly ReportEntry[];
  readonly metadata?: MetadataMap | undefined;
};

export type { Moves };

export type ComparisonRequest = MoveFields & {
  readonly analyzers: readonly unknown[];
  readonly baseRun: ComparisonRun;
  readonly headRun: ComparisonRun;
  readonly toolErrors: ReportEntry[];
  readonly touchedCode?: TouchedCode | undefined;
};

export type FindingComparison = {
  readonly newFindings: readonly Finding[];
  readonly resolvedFindings: readonly Finding[];
  readonly unchangedFindings: readonly Finding[];
  readonly changedMetrics: readonly ReportEntry[];
};

export type AnalyzerOutcome = {
  readonly result: FindingComparison;
  readonly tool: ReportEntry;
};

type RedBase = ReadonlyMap<unknown, readonly Finding[]>;

type AnalyzerContext = ComparisonRequest & {
  readonly analyzer: unknown;
  readonly index: number;
  readonly notes: ReportEntry[];
  readonly redBase: RedBase;
};

type NamedContext = AnalyzerContext & { readonly name: string };

type ComparedContext = NamedContext & {
  readonly baseFindings: readonly Finding[];
  readonly headFindings: readonly Finding[];
  readonly unknownFailures: readonly Finding[] | undefined;
};

const plainText: (text: string) => string = withoutAnsi;
const redBaseOf: (request: {
  readonly names: readonly string[];
  readonly baseRun: ComparisonRun;
  readonly headRun: ComparisonRun;
}) => RedBase = redBaseAnalyzers;
const failuresOf: (request: {
  readonly name: string;
  readonly baseRun: ComparisonRun;
  readonly headRun: ComparisonRun;
  readonly redBase: RedBase;
}) => readonly Finding[] | undefined = baseFailuresOf;
const noteOf: (name: string, finding: Finding) => ReportEntry = baseNoteOf;
const testsUnmeasuredRules: readonly unknown[] = TESTS_UNMEASURED_RULES;

export function compareAnalyzers(context: ComparisonRequest): {
  readonly outcomes: AnalyzerOutcome[];
  readonly notes: ReportEntry[];
} {
  const { analyzers, baseRun, headRun, toolErrors } = context;
  const names = analyzers.map((analyzer, index) => nameOf(analyzer, index));
  const redBase = redBaseOf({ names, baseRun, headRun });
  const notes: ReportEntry[] = [];
  const outcomes = analyzers.map((analyzer, index) =>
    compareAnalyzer({ ...context, analyzer, index, toolErrors, notes, redBase }),
  );
  const failureNotes = withoutConsequenceNotes(notes);
  return {
    outcomes,
    notes:
      context.touchedCode?.testsRemoved === true
        ? [...failureNotes, ...removalNotes(failureNotes, context.touchedCode)]
        : failureNotes,
  };
}

function withoutConsequenceNotes(notes: ReportEntry[]): ReportEntry[] {
  return notes.some(({ rule }) => testsUnmeasuredRules.includes(rule))
    ? notes.filter(({ rule }) => testsUnmeasuredRules.includes(rule))
    : notes;
}

function baseFindingsOf({ name, baseRun, toolErrors, notes, redBase }: NamedContext): Finding[] {
  const findings = baseRun.reports.get(name)?.findings ?? [];
  const failures = redBase.get(name);
  if (failures === undefined) {
    return withoutEmittedToolErrors(findings, 'base', toolErrors);
  }
  const failureNotes = failures.map((failure) => noteOf(name, failure));
  appendAll(notes, failureNotes);
  return withoutEmittedToolErrors(
    findings.filter((finding) => !failures.includes(finding)),
    'base',
    toolErrors,
  );
}

function crashNotes(
  name: string,
  baseRun: ComparisonRun,
  headReport: AnalyzerReport | undefined,
): ReportEntry[] {
  return baseOnlyCrashes(baseRun.reports.get(name), headReport).map((crash) =>
    noteOf(name, {
      ...crash,
      message: `${crash.message} Findings there that this change did not edit are not counted as new.`,
    }),
  );
}

function compareAnalyzer(context: AnalyzerContext): AnalyzerOutcome {
  const { analyzer, index, baseRun, headRun, toolErrors } = context;
  const name = nameOf(analyzer, index);
  const headReport = headRun.reports.get(name);
  const stopped = stoppedAtCompileErrors(headReport);
  const baseEmitted = baseFindingsOf({ ...context, name });
  appendAll(context.notes, crashNotes(name, baseRun, headReport));
  const headEmitted = withoutEmittedToolErrors(headReport?.findings ?? [], 'head', toolErrors);
  const skipped = skippedToolsOf(toolErrors);
  const baseFindings = withoutTools(baseEmitted, skipped);
  const headFindings = withoutTools(headEmitted, skipped);
  const unknownFailures = failuresOf({ ...context, name });
  const comparable = isComparable(name, {
    stopped,
    baseReport: baseRun.reports.get(name),
    headReport,
    unknownFailures,
    toolErrors,
  });
  const compared = stopped ? { baseFindings: [], unknownFailures: undefined } : {};
  const result = comparable
    ? compareOrReportError({
        ...context,
        name,
        baseFindings,
        headFindings,
        unknownFailures,
        ...compared,
      })
    : emptyComparison();
  return {
    result,
    tool: toolSummary({ ...context, name, baseFindings, headFindings, result, unknownFailures }),
  };
}

function skippedToolsOf(toolErrors: readonly ReportEntry[]): ReadonlySet<unknown> {
  return new Set(
    toolErrors.filter(({ rule }) => rule === TOOL_SKIPPED_RULE).map(({ tool }) => tool),
  );
}

function withoutTools(findings: readonly Finding[], tools: ReadonlySet<unknown>): Finding[] {
  return tools.size === 0 ? [...findings] : findings.filter(({ tool }) => !tools.has(tool));
}

function stoppedAtCompileErrors(report: AnalyzerReport | undefined): boolean {
  return (report?.findings ?? []).some(
    ({ rule, classification }) =>
      rule === COMPILE_FAILED_SKIPPED_RULE && classification === 'tool-error',
  );
}

function compareOrReportError(context: ComparedContext): FindingComparison {
  const { name, baseFindings, headFindings, toolErrors } = context;
  try {
    const result = compareFindings({
      baseFindings: withoutUnmeasuredMutants(baseFindings, context),
      headFindings: withoutHeadUnmeasured(headFindings, context),
      baseToHeadRenames: context.baseToHeadRenames,
      baseToHeadDirectories: context.baseToHeadDirectories,
      baseToHeadPackages: context.baseToHeadPackages,
      baseToHeadDeclared: context.baseToHeadDeclared,
      touchedCode: context.touchedCode,
      unknownOnBase: unknownOnBaseOf(context),
    });
    return {
      newFindings: withoutEmittedToolErrors(result.newFindings, 'head', toolErrors),
      resolvedFindings: result.resolvedFindings,
      unchangedFindings: result.unchangedFindings,
      changedMetrics: result.changedMetrics,
    };
  } catch (error) {
    toolErrors.push({
      tool: name,
      snapshot: 'comparison',
      message: plainText(messageOf(error)),
    });
    return emptyComparison();
  }
}

function toolSummary(
  context: ComparedContext & { readonly result: FindingComparison },
): ReportEntry {
  const { analyzer, name, baseRun, headRun, baseFindings, headFindings, result } = context;
  const resolved = mergeMetadata(baseRun.metadata, headRun.metadata);
  const baseElapsedMs = baseRun.timings.get(name);
  const headElapsedMs = headRun.timings.get(name);
  const skippedBecause =
    headRun.skipped?.get(name) ??
    (context.unknownFailures === undefined ? baseRun.skipped?.get(name) : undefined);
  return {
    name,
    ...(skippedBecause === undefined ? {} : { skippedBecause }),
    version: metadataOf(analyzer, 'version', resolved),
    configurationHash: metadataOf(analyzer, 'configurationHash', resolved),
    base: baseFindings.length,
    head: headFindings.length,
    new: result.newFindings.length,
    resolved: result.resolvedFindings.length,
    unchanged: result.unchangedFindings.length,
    changedMetrics: result.changedMetrics.length,
    baseElapsedMs,
    headElapsedMs,
    elapsedMs: (baseElapsedMs ?? 0) + (headElapsedMs ?? 0),
  };
}

function withoutEmittedToolErrors(
  findings: readonly Finding[],
  snapshot: string,
  toolErrors: ReportEntry[],
): Finding[] {
  return findings.filter((finding) => {
    if (finding.classification !== 'tool-error') {
      return true;
    }
    if (snapshot === 'base' && finding.rule === RULE_CRASHED_RULE) {
      return false;
    }
    toolErrors.push({
      tool: finding.tool,
      snapshot,
      rule: finding.rule,
      path: finding.path,
      message: finding.message,
    });
    return false;
  });
}

function emptyComparison(): FindingComparison {
  return {
    newFindings: [],
    resolvedFindings: [],
    unchangedFindings: [],
    changedMetrics: [],
  };
}
