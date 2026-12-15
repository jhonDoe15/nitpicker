import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { exceptionHint } from '../../../../shared/rules/exceptions.mts';
import { normalizeReportPath } from '../../../../shared/ingest/report-records.mts';
import { ingestErrorProne } from '../../ingest/errorprone/errorprone.mts';
import { isClassExempt } from './exemptions/class-exemptions.mts';
import { isFormatterOwned } from './layout/formatter-owned.mts';
import { isIntegrationTestName } from './exemptions/test-class-names.mts';
import { isLombokGenerated } from './lombok/lombok-generated.mts';
import { isClosedByUsing } from './reactive/closed-supplier.mts';
import { compiledSources, sourceReader } from './lombok/source-text.mts';
import { withoutFluentCalls } from './fluent/fluent-returns.mts';
import { withGroupedTestCalls } from './floods/ignored-result-floods.mts';
import { errorProneChecks } from './checks/checks-docs.mts';
import type { ErrorProneChecks } from './checks/checks-shape.mts';
import { callUntyped } from '../typed/java-values.mts';
import { fieldOf, fieldsOf, listOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import {
  nextColumn,
  positionIn,
  withEngineDiagnostics,
} from '../../builds/errorprone/engine-diagnostics.mts';

type ReportContext = Readonly<Record<string, unknown>> & { readonly reportRoot: string };
type Placement = {
  readonly roots: readonly string[];
  readonly lintedRoots: readonly string[];
  readonly outside: Set<string>;
};
type Finding = Readonly<Record<string, unknown>>;

const ERROR_PRONE_REPORT = 'errorprone.json';
const SENTENCE_END = /[.?!:]$/u;
const LISTED_OUTSIDE_FILES = 5;

function guavaRead(manifest: unknown, testRoots: readonly string[]): (file: string) => boolean {
  return (file) => fieldOf(manifest, inRoots(file, testRoots) ? 'testGuava' : 'guava') !== false;
}

export function readErrorProneFindings(context: ReportContext): Finding[] {
  const reportPath = path.join(context.reportRoot, ERROR_PRONE_REPORT);
  if (!existsSync(reportPath)) {
    return [toolError('missing-report', `Error Prone wrote no report at ${reportPath}.`)];
  }
  const roots = textsOf(context['roots']);
  const placement = {
    roots,
    lintedRoots: textsOf(context['lintedRoots']),
    outside: new Set<string>(),
  };
  const manifest = context['manifest'];
  const testRoots = textsOf(fieldOf(manifest, 'testSourceRoots'));
  const report = withEngineDiagnostics(
    JSON.parse(readFileSync(reportPath, 'utf8')),
    context.reportRoot,
  );
  const readSource = sourceReader(context.reportRoot);
  const { diagnostics, crashes, enumsReported } = splitCrashes(report, readSource);
  const checks = errorProneChecks();
  const exempted = withoutExemptCode(diagnostics, readSource, checks);
  const reportRoots = projectReportRoots(context.reportRoot, context['modules']);
  const ingested = callUntyped(
    ingestErrorProne,
    withoutFluentReturns(exempted, reportRoots, readSource),
    {
      resolvePath: (file: string) => lintedPath(file, placement),
      guava: guavaRead(manifest, testRoots),
    },
  );
  return [
    ...withGroupedTestCalls(
      listOf(fieldOf(ingested, 'findings'))
        .filter((finding) => !isFormatterOwned(finding, context['javaStyle']))
        .map((finding) => fieldsOf(finding)),
      (file) => inRoots(file, testRoots),
    ).map((finding) => withExceptionRoute(finding, testRoots, checks)),
    ...(placement.outside.size === 0 ? [] : [unmappedError(placement.outside, roots)]),
    ...crashNotes(crashes, roots, enumsReported),
  ];
}

function isCrash(diagnostic: unknown): boolean {
  return typeof fieldOf(diagnostic, 'crash') === 'string';
}

/** The diagnostics, with the findings recovered from known crashes, apart from the crashes themselves. */
function splitCrashes(
  diagnostics: unknown,
  readSource: (file: unknown) => string,
): { diagnostics: unknown; crashes: unknown[]; enumsReported: boolean } {
  if (!Array.isArray(diagnostics)) {
    return { diagnostics, crashes: [], enumsReported: false };
  }
  const all = listOf(diagnostics);
  const crashes = all.filter((diagnostic) => isCrash(diagnostic));
  const recovered = crashes.flatMap((crash) => crashedEnumName(crash, readSource));
  return {
    diagnostics: [...all.filter((diagnostic) => !isCrash(diagnostic)), ...recovered],
    crashes,
    enumsReported: recovered.length > 0,
  };
}

const IDENTIFIER_NAME = 'IdentifierName';
const KNOWN_CRASHES = new Map([
  [
    'UnnecessarilyFullyQualified',
    /JCIdent cannot be cast to (?:class )?com\.sun\.source\.tree\.MemberSelectTree/u,
  ],
  // Building the rename of a private enum whose name is not UpperCamelCase: the type javac writes for each
  // constant has no end position.
  [IDENTIFIER_NAME, /SourcePositionException: invalid source position/u],
]);
const ENUM_DECLARATION = /\benum\s+[\p{L}_$][\p{L}\p{N}_$]*/u;

function isKnownCrash(check: string, cause: unknown): boolean {
  return typeof cause === 'string' && KNOWN_CRASHES.get(check)?.test(cause) === true;
}

/**
 * The IdentifierName finding Error Prone crashed on, as a diagnostic: the known crash comes from a constant of a
 * private enum whose name is not UpperCamelCase, so the nearest enum declaration above it is the one it names.
 */
function crashedEnumName(crash: unknown, readSource: (file: unknown) => string): Finding[] {
  const check = textOf(fieldOf(crash, 'crash'));
  if (check !== IDENTIFIER_NAME || !isKnownCrash(check, fieldOf(crash, 'cause'))) {
    return [];
  }
  const file = textOf(fieldOf(crash, 'file'));
  const text = readSource(file);
  const lines = text.split('\n').slice(0, Number(fieldOf(crash, 'line')));
  const index = lines.findLastIndex((line) => ENUM_DECLARATION.test(line));
  if (index === -1) {
    return [];
  }
  const before = textOf(lines[index]).slice(0, textOf(lines[index]).search(ENUM_DECLARATION));
  const column = before.split('').reduce(nextColumn, 1);
  return [
    {
      file,
      line: index + 1,
      endLine: index + 1,
      column,
      position: positionIn(text, index + 1, column),
      kind: 'WARNING',
      message: `[${IDENTIFIER_NAME}] Classes should be named in UpperCamelCase`,
      classAnnotations: [],
    },
  ];
}

/** One note per crashed check, naming the files it crashed on and so did not check. */
function crashNotes(
  crashes: readonly unknown[],
  roots: readonly string[],
  enumsReported: boolean,
): Finding[] {
  const byCheck = Map.groupBy(crashes, (crash) => textOf(fieldOf(crash, 'crash')));
  return [...byCheck].map(([check, crashed]) => crashError(check, crashed, roots, enumsReported));
}

function crashError(
  check: string,
  crashed: readonly unknown[],
  roots: readonly string[],
  enumsReported: boolean,
): Finding {
  const places = crashed.map((crash) => {
    const file = textOf(fieldOf(crash, 'file'));
    const [relative = file] = projectRelative(file, roots);
    return `${relative}:${textOf(fieldOf(crash, 'line'))}`;
  });
  const cause = fieldOf(crashed[0], 'cause');
  const why = typeof cause === 'string' && cause !== '' ? ` (${cause})` : '';
  const known = crashed.every((crash) => isKnownCrash(check, fieldOf(crash, 'cause')));
  const files = places.length === 1 ? 'that file' : 'those files';
  const reported =
    enumsReported && check === IDENTIFIER_NAME ? " nitpicker reports the enum's name itself." : '';
  const consequence = known
    ? `, a known Error Prone bug, so it did not check ${files} and only its findings there are missing.` +
      `${reported} The crash is not a problem in this code.`
    : `, so it did not check ${files}; its findings in the other files and the findings of the other ` +
      'checks are kept. The crash is an Error Prone bug, not a problem in this code.';
  return {
    ...toolError(
      'check-crashed',
      `Error Prone's ${check} check crashed on ${places.join(', ')}${why}${consequence}`,
    ),
    identity: `check-crashed:${check}`,
    ...(known ? { classification: 'descriptive' } : {}),
  };
}

function toolError(rule: string, message: string): Finding {
  return {
    tool: 'errorprone',
    rule,
    path: '.',
    identity: rule,
    message,
    classification: 'tool-error',
  };
}

function unmappedError(outside: ReadonlySet<string>, roots: readonly string[]): Finding {
  const files = [...outside].toSorted();
  return toolError(
    'unmapped-path',
    `Error Prone reported ${String(files.length)} file(s) outside the project (${roots.join(', ')}), ` +
      `so their findings cannot be placed: ${files.slice(0, LISTED_OUTSIDE_FILES).join(', ')}`,
  );
}

function withoutExemptCode(
  diagnostics: unknown,
  readSource: unknown,
  checks: ErrorProneChecks,
): string {
  if (!Array.isArray(diagnostics)) {
    return JSON.stringify(diagnostics);
  }
  const texts = new Map<string, unknown>();
  function sourceOf(file: string): unknown {
    if (!texts.has(file)) {
      texts.set(file, callUntyped(readSource, file));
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
  readSource: unknown,
): string {
  const diagnostics: unknown = JSON.parse(json);
  if (!Array.isArray(diagnostics)) {
    return json;
  }
  const sources = [...new Set(reportRoots.flatMap((root) => textsOf(compiledSources(root))))];
  return JSON.stringify(callUntyped(withoutFluentCalls, diagnostics, { sources, readSource }));
}

function withExceptionRoute(
  finding: Finding,
  testRoots: readonly string[],
  checks: ErrorProneChecks,
): Finding {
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
  return roots.some((root) => file.startsWith(`${root}/`));
}

function relativeTo(file: string, root: string): string | undefined {
  const normalized: unknown = normalizeReportPath(file, root);
  return typeof normalized === 'string' ? normalized : caseInsensitiveRelative(file, root);
}

function projectRelative(file: string, roots: readonly string[]): string[] {
  return roots.map((root) => relativeTo(file, root)).filter((relative) => relative !== undefined);
}

function slashed(text: string): string {
  return text.replaceAll('\\', '/');
}

function caseInsensitiveRelative(file: string, root: string): string | undefined {
  if (process.platform !== 'win32') {
    return undefined;
  }
  const prefix = `${slashed(root).replace(/\/+$/u, '')}/`;
  const candidate = slashed(file);
  if (!candidate.toLowerCase().startsWith(prefix.toLowerCase())) {
    return undefined;
  }
  const normalized: unknown = normalizeReportPath(candidate.slice(prefix.length));
  return typeof normalized === 'string' ? normalized : undefined;
}

function lintedPath(file: string, { roots, lintedRoots, outside }: Placement): string | undefined {
  const relatives = projectRelative(file, roots);
  if (relatives.length === 0) {
    outside.add(file);
    return undefined;
  }
  return relatives.find((relative) =>
    lintedRoots.some((sourceRoot) => relative.startsWith(`${sourceRoot}/`)),
  );
}
