import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { exceptionHint } from '../../../../shared/rules/exceptions.mts';
import { ingestErrorProne } from '../../ingest/errorprone/errorprone.mts';
import { isClassExempt } from './exemptions/class-exemptions.mts';
import { isFormatterOwned } from './layout/formatter-owned.mts';
import { isIntegrationTestName } from './exemptions/test-class-names.mts';
import { isLombokGenerated } from './lombok/lombok-generated.mts';
import { isClosedByUsing } from './reactive/closed-supplier.mts';
import { projectSources, type SourceLists, sourceReader } from './lombok/source-text.mts';
import { withoutFluentCalls, type DeclarationCache } from './fluent/fluent-returns.mts';
import { withGroupedTestCalls } from './floods/ignored-result-floods.mts';
import { errorProneChecks } from './checks/checks-docs.mts';
import type { ErrorProneChecks } from './checks/checks-shape.mts';
import { attempt } from '../../../../shared/values/attempt/attempt.mts';
import {
  fieldOf,
  listOf,
  messageOf,
  parseJson,
  textOf,
  textsOf,
} from '../../../../shared/values/readers.mts';
import { withEngineDiagnostics } from '../../builds/errorprone/engine-diagnostics.mts';
import { crashNotes, splitCrashes } from './crashes/error-prone-crashes.mts';
import { projectRelative, toolError } from './crashes/error-prone-places.mts';
import { findingsOf, type JavaFinding } from '../typed/java-values.mts';
import { isInOutsideRoot } from '../../builds/paths/outside-roots.mts';
import { liesUnderRoot } from '../../builds/paths/module-path.mts';

type ReportContext = Readonly<Record<string, unknown>> & {
  readonly reportRoot: string;
  readonly declarations?: DeclarationCache;
  readonly sourceLists?: SourceLists;
};
type Placement = {
  readonly roots: readonly string[];
  readonly lintedRoots: readonly string[];
  readonly outside: Set<string>;
  readonly skipped: (file: string) => boolean;
};

const ERROR_PRONE_REPORT = 'errorprone.json';
const SENTENCE_END = /[.?!:]$/u;
const LISTED_OUTSIDE_FILES = 5;

function guavaRead(manifest: unknown, testRoots: readonly string[]): (file: string) => boolean {
  return (file) => fieldOf(manifest, inRoots(file, testRoots) ? 'testGuava' : 'guava') !== false;
}

function placementOf(context: ReportContext): Placement {
  const roots = textsOf(context['roots']);
  const manifest = context['manifest'];
  const moduleDir = textOf(fieldOf(context['module'], 'moduleDir') ?? '');
  return {
    roots,
    lintedRoots: textsOf(context['lintedRoots']),
    outside: new Set<string>(),
    skipped: (file: string) => isInOutsideRoot(file, { roots, moduleDir, manifest }),
  };
}

function reportedFindings(
  written: unknown,
  context: ReportContext,
  placement: Placement,
): JavaFinding[] {
  const manifest = context['manifest'];
  const testRoots = textsOf(fieldOf(manifest, 'testSourceRoots'));
  const report = withEngineDiagnostics(written, context.reportRoot);
  const readSource = sourceReader(context.reportRoot);
  const { diagnostics, crashes, enumsReported } = splitCrashes(report, readSource);
  const checks = errorProneChecks();
  const exempted = withoutExemptCode(diagnostics, readSource, checks);
  const reportRoots = projectReportRoots(context.reportRoot, context['modules']);
  const ingested = ingestErrorProne(withoutFluentReturns(exempted, reportRoots, context), {
    resolvePath: (file: string) => lintedPath(file, placement),
    guava: guavaRead(manifest, testRoots),
  });
  return [
    ...withGroupedTestCalls(
      findingsOf(fieldOf(ingested, 'findings')).filter(
        (finding) => !isFormatterOwned(finding, context['javaStyle']),
      ),
      (file) => inRoots(file, testRoots),
    ).map((finding) => withExceptionRoute(finding, testRoots, checks)),
    ...(placement.outside.size === 0 ? [] : [unmappedError(placement.outside, placement.roots)]),
    ...crashNotes(crashes, placement.roots, enumsReported),
  ];
}

export function readErrorProneFindings(context: ReportContext): JavaFinding[] {
  const reportPath = path.join(context.reportRoot, ERROR_PRONE_REPORT);
  if (!existsSync(reportPath)) {
    return [toolError('missing-report', `Error Prone wrote no report at ${reportPath}.`)];
  }
  const written = attempt(() => parseJson(readFileSync(reportPath, 'utf8')));
  if (!written.ok) {
    const reason = messageOf(written.error);
    return [toolError('unreadable-report', `Cannot read ${reportPath}: ${reason}`)];
  }
  return reportedFindings(written.value, context, placementOf(context));
}

export function errorProneFindings(readAhead: unknown, context: ReportContext): JavaFinding[] {
  const own = fieldOf(readAhead, context.reportRoot);
  return own === undefined ? readErrorProneFindings(context) : findingsOf(own);
}

function unmappedError(outside: ReadonlySet<string>, roots: readonly string[]): JavaFinding {
  const files = [...outside].toSorted();
  return toolError(
    'unmapped-path',
    `Error Prone reported ${String(files.length)} file(s) outside the project (${roots.join(', ')}), ` +
      `so their findings cannot be placed: ${files.slice(0, LISTED_OUTSIDE_FILES).join(', ')}`,
  );
}

function withoutExemptCode(
  diagnostics: unknown,
  readSource: (file: string) => string | undefined,
  checks: ErrorProneChecks,
): string {
  if (!Array.isArray(diagnostics)) {
    return JSON.stringify(diagnostics);
  }
  const texts = new Map<string, unknown>();
  function sourceOf(file: string): unknown {
    if (!texts.has(file)) {
      texts.set(file, readSource(file));
    }
    return texts.get(file);
  }
  return JSON.stringify(
    listOf(diagnostics).filter(
      (diagnostic) =>
        !(
          isClassExempt(diagnostic, checks.classExemptions) ||
          isIntegrationTestName(diagnostic) ||
          isLombokGenerated(diagnostic, sourceOf(textOf(fieldOf(diagnostic, 'file')))) ||
          isClosedByUsing(diagnostic, sourceOf(textOf(fieldOf(diagnostic, 'file'))))
        ),
    ),
  );
}

function projectReportRoots(reportRoot: string, modules: unknown): string[] {
  const others = listOf(modules)
    .map((module) => fieldOf(module, 'reportRoot'))
    .filter((root) => typeof root === 'string');
  return [...new Set([reportRoot, ...textsOf(others)])];
}

function withoutFluentReturns(
  json: string,
  reportRoots: readonly string[],
  { declarations = new Map(), sourceLists }: ReportContext,
): string {
  const diagnostics: unknown = JSON.parse(json);
  if (!Array.isArray(diagnostics)) {
    return json;
  }
  const project = projectSources(reportRoots, sourceLists);
  return JSON.stringify(withoutFluentCalls(diagnostics, { ...project, cache: declarations }));
}

function withExceptionRoute(
  finding: JavaFinding,
  testRoots: readonly string[],
  checks: ErrorProneChecks,
): JavaFinding {
  const findingPath = textOf(finding['path']);
  if (checks.certainBugs.includes(textOf(finding['rule'])) && !inRoots(findingPath, testRoots)) {
    return finding;
  }
  const rule = `${textOf(finding['tool'])}/${textOf(finding['rule'])}`;
  const message = textOf(finding['message']);
  const sentence = SENTENCE_END.test(message) ? message : `${message}.`;
  return { ...finding, message: `${sentence} ${textOf(exceptionHint(rule, findingPath))}` };
}

function inRoots(file: string, roots: readonly string[]): boolean {
  return roots.some((root) => liesUnderRoot(root, file));
}

function lintedPath(file: string, placement: Placement): string | undefined {
  const { roots, lintedRoots, outside, skipped } = placement;
  const relatives = projectRelative(file, roots);
  if (relatives.length === 0) {
    if (!skipped(file)) {
      outside.add(file);
    }
    return undefined;
  }
  return relatives.find((relative) =>
    lintedRoots.some((sourceRoot) => liesUnderRoot(sourceRoot, relative)),
  );
}
