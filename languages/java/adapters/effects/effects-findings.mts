import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { createIdentityCounter } from '../../../../shared/ingest/report-records.mts';
import { exceptionHint } from '../../../../shared/rules/exceptions.mts';
import {
  sourceFileOf as untypedSourceFileOf,
  sourceLocator,
} from '../source-locator/source-locator.mts';
import type { Finding } from '../../../../shared/values/findings.mts';
import {
  fieldOf,
  numberOr,
  parseJson,
  textOf,
  textsOf,
} from '../../../../shared/values/readers.mts';
import { callUntyped, type JavaFinding } from '../typed/java-values.mts';
import { LOST_UPDATE } from '../../catalog/rules/effects-rule-names.mts';
import { EFFECTS_MESSAGES } from './effects-messages.mts';
import { EFFECTS_TOOL, noticesOf } from './effects-notices.mts';
import { reportOf, type EffectsReport, type LocatedFact } from './effects-types.mts';
import { addToGroup } from '../../../../shared/lists/lists.mts';
import { settledBodies } from '../../builds/build-index/bodies/open-bodies.mts';

type Locator = (packageDirectory: string, fileName: string) => string | undefined;
type Resolve = (className: string, fileName: string | undefined) => string | undefined;
type ReadOptions = { resolvePath: Resolve; kotlin?: true | false };
type Spans = Map<string, { first: number; last: number }[]>;
type EffectsContext = {
  readonly manifest: { readonly effects?: unknown; readonly kotlinSourceRoots?: unknown };
  readonly projectRoot: string;
  readonly sourceRoots: readonly string[];
  readonly reportRoot: string;
  readonly kotlin: boolean;
  readonly buildIndex?: unknown;
};

const sourceFileOf: (
  locate: Locator,
  className: string,
  fileName: string | undefined,
) => string | undefined = untypedSourceFileOf;
const messageFor: Readonly<Record<string, unknown>> = EFFECTS_MESSAGES;

const EFFECTS_REPORT = 'effects.json';
const REPORT_ONLY_RULES: ReadonlySet<string> = new Set([LOST_UPDATE]);
const LOOP_RULE = 'IoCallInLoop';
const CATCH_RULE = 'SpringNoSwallowedTransactionException';
const REACTIVE_RULE = 'ReactiveLookupPerElement';
const REACTIVE_FAN_OUT_RULES = new Set(['UnboundedReactiveFanOut']);
const LOOP_RULES = new Set([
  LOOP_RULE,
  'SpringDataNoSaveInLoop',
  'SpringDataBatchOfOne',
  'SpringDataRowWriteInLoop',
  'SpringDataSaveInLoopHelper',
  'SpringDataNoFlush',
]);

function languageOf(file: string): string {
  return file.endsWith('.kt') ? 'kotlin' : 'java';
}

function requireReadableClasses({ classes, skipped }: EffectsReport): void {
  if (classes === 0 && skipped > 0) {
    throw new Error(
      `The effects engine could not read any of the ${String(skipped)} class files of the module, so it checked nothing; class files of a newer Java release than the engine reads are the usual cause: compile for an older release, or upgrade nitpicker`,
    );
  }
}

function readReport(reportRoot: string): EffectsReport {
  const file = path.join(reportRoot, EFFECTS_REPORT);
  if (!existsSync(file)) {
    throw new Error(`The effects report ${EFFECTS_REPORT} is missing`);
  }
  const report = reportOf(parseJson(readFileSync(file, 'utf8')));
  requireReadableClasses(report);
  return report;
}

function locatedFacts(
  covered: EffectsReport['covered'],
  resolve: (className: string, fileName: string) => string | undefined,
): LocatedFact[] {
  return covered.flatMap((fact) => {
    const filePath = resolve(fact.className, fact.fileName);
    return filePath === undefined ? [] : [{ ...fact, path: filePath }];
  });
}

export function readEffectsReport(
  reportRoot: string,
  { resolvePath, kotlin = false }: ReadOptions,
): { findings: Finding[]; covered: LocatedFact[] } {
  const report = readReport(reportRoot);
  function resolve(className: string, fileName: string): string | undefined {
    const filePath = resolvePath(className, fileName === '' ? undefined : fileName);
    return filePath === undefined || (!kotlin && filePath.endsWith('.kt')) ? undefined : filePath;
  }
  const counters = new Map<string, (key: string) => string>();
  const findings = report.violations.flatMap((violation) => {
    const { rule, className, fileName, line, firstLine, detail } = violation;
    const describe = messageFor[rule];
    if (describe === undefined) {
      throw new Error(`Unknown effects rule ${rule} in ${EFFECTS_REPORT}`);
    }
    const filePath = resolve(className, fileName);
    if (filePath === undefined || fieldOf(violation.raw, 'alsoReportedBy') !== undefined) {
      return [];
    }
    const unique = counters.get(filePath) ?? createIdentityCounter();
    counters.set(filePath, unique);
    const message = textOf(callUntyped(describe, violation.raw, languageOf(filePath)));
    return [
      {
        tool: EFFECTS_TOOL,
        rule,
        path: filePath,
        identity: unique(`${rule}:${detail}`),
        message: `${message} ${exceptionHint(`${EFFECTS_TOOL}/${rule}`, filePath)}`,
        classification: REPORT_ONLY_RULES.has(rule) ? 'descriptive' : 'enforceable',
        location: { line },
        firstLine,
      },
    ];
  });
  return {
    findings: [...findings, ...noticesOf(report)],
    covered: locatedFacts(report.covered, resolve),
  };
}

function withoutFirstLine<Subject extends JavaFinding>(finding: Subject): Subject {
  const kept = { ...finding };
  Reflect.deleteProperty(kept, 'firstLine');
  return kept;
}

function spanOf(source: object): { first: number; last: number } {
  const last = numberOr(
    fieldOf(fieldOf(source, 'location'), 'line'),
    numberOr(fieldOf(source, 'line'), 0),
  );
  return { first: Math.min(numberOr(fieldOf(source, 'firstLine'), last), last), last };
}

function within(spans: Spans, file: string, line: number): boolean {
  return (spans.get(file) ?? []).some(({ first, last }) => first <= line && line <= last);
}

function spansBy(entries: readonly (JavaFinding | LocatedFact)[]): Spans {
  const spans: Spans = new Map();
  for (const entry of entries) {
    addToGroup(spans, entry.path, spanOf(entry));
  }
  return spans;
}

function linesOf(
  findings: readonly JavaFinding[],
  rules: ReadonlySet<string>,
): Map<string, number[]> {
  const lines = new Map<string, number[]>();
  for (const { tool, rule, path: file, location } of findings) {
    if (tool !== EFFECTS_TOOL && rules.has(rule) && location?.line !== undefined) {
      addToGroup(lines, file, location.line);
    }
  }
  return lines;
}

function coveredByOtherTool(finding: JavaFinding, lines: Map<string, number[]>): boolean {
  const { first, last } = spanOf(finding);
  return (lines.get(finding.path) ?? []).some((line) => first <= line && line <= last);
}

function inQuietCatch(finding: JavaFinding, quiet: readonly LocatedFact[]): boolean {
  const { rule, path: file, location } = finding;
  return (
    rule === CATCH_RULE &&
    quiet.some((fact) => fact.path === file && fact['line'] === location?.line)
  );
}

export function withoutCoveredLines(
  findings: readonly JavaFinding[],
  covered: readonly LocatedFact[] = [],
): JavaFinding[] {
  const loopLines = linesOf(findings, LOOP_RULES);
  const effects = findings.filter(
    (finding) => finding.tool === EFFECTS_TOOL && finding.rule === LOOP_RULE,
  );
  const reactiveLines = linesOf(findings, REACTIVE_FAN_OUT_RULES);
  const quiet = covered.filter((fact) => fact['rule'] === CATCH_RULE);
  const exempt = spansBy(
    covered.filter((fact) => fact['rule'] !== CATCH_RULE && fact.verdict === 'exempt'),
  );
  const kept = spansBy([...covered.filter(({ verdict }) => verdict === 'owned'), ...effects]);
  return findings
    .filter((finding) => {
      if (finding.tool === EFFECTS_TOOL && finding.rule === REACTIVE_RULE) {
        return !coveredByOtherTool(finding, reactiveLines);
      }
      if (finding.tool === EFFECTS_TOOL) {
        return finding.rule !== LOOP_RULE || !coveredByOtherTool(finding, loopLines);
      }
      if (inQuietCatch(finding, quiet)) {
        return false;
      }
      const line = finding.location?.line;
      return (
        finding.rule !== LOOP_RULE ||
        line === undefined ||
        !within(exempt, finding.path, line) ||
        within(kept, finding.path, line)
      );
    })
    .map(withoutFirstLine);
}

export function withEffectsFindings(
  context: EffectsContext,
  findings: readonly JavaFinding[],
): readonly JavaFinding[] {
  if (context.manifest.effects !== true) {
    return findings;
  }
  const { projectRoot, sourceRoots, manifest } = context;
  const locate = sourceLocator(projectRoot, [
    ...sourceRoots,
    ...(context.kotlin ? textsOf(manifest.kotlinSourceRoots) : []),
  ]);
  const effects = readEffectsReport(context.reportRoot, {
    resolvePath: (className: string, fileName: string | undefined) =>
      sourceFileOf(locate, className, fileName),
    kotlin: context.kotlin,
  });
  const covered = settledBodies(effects.covered, context.buildIndex);
  return withoutCoveredLines([...findings, ...effects.findings], covered);
}
