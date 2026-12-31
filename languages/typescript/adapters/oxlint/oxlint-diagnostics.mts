import { readFileSync } from 'node:fs';
import { messageOf } from '../../../../shared/values/readers.mts';
import { reportedRuleKey } from './oxlint-translation.mts';
import {
  TROUBLESHOOTING_ANCHORS,
  troubleshootingError,
} from '../../../../shared/messages/troubleshooting.mts';
import { type ReportedFiles, reportedFiles } from './stage/reported-files.mts';
import type {
  LintMessage,
  LintResult,
  Naming,
  OxlintDiagnostic,
  Position,
} from './plan/oxlint-shapes.mts';

const BYTE_ORDER_MARK = Buffer.from('\uFEFF');
const UNICODE_SEPARATORS = [Buffer.from('\u2028'), Buffer.from('\u2029')];
const SEPARATOR_LEAD_BYTE = Buffer.from('\u2028')[0];
const LINE_FEED = '\n'.charCodeAt(0);
const CARRIAGE_RETURN = '\r'.charCodeAt(0);

type Locate = (offset: number) => Position;

type ReportedPosition = Position & { readonly endLine: number; readonly endColumn: number };

const SENTINEL_HINT = / Unused [a-z ]+ should match \/\[\^\\s\\S\]\/\./gu;
const IRREGULAR_WHITESPACE_RULE = 'no-irregular-whitespace';
const PRIVATE_MEMBERS_CODE = 'eslint(no-unused-private-class-members)';
const HASH = '#'.charCodeAt(0);
const MESSAGE_IN_HELP_RULES = new Set(['no-restricted-imports', 'no-restricted-properties']);
export class UnmappedDiagnosticError extends Error {}

const TSCONFIG_ERROR_CODE = 'typescript(tsconfig-error)';
const COMPILER_ERROR_CODE = /^TS\(\d+\)$/u;
const COMPILER_REJECTION = /^TS\(\d+\): /u;

export function isCompilerRejection(message: LintMessage): boolean {
  return message.fatal === true && COMPILER_REJECTION.test(message.message);
}

export function eslintShapedResults(
  stage: string,
  diagnostics: readonly OxlintDiagnostic[],
  { naming, listed }: { readonly naming: Naming; readonly listed: readonly string[] },
): LintResult[] {
  const reported = distinctDiagnostics(diagnostics).filter(
    (diagnostic) => !isIgnoredDiagnostic(diagnostic),
  );
  rejectTsconfigErrors(stage, reported);
  const stagedFiles: ReportedFiles = reportedFiles(stage, listed);
  const located = reported.flatMap((diagnostic) =>
    stagedFiles(diagnostic.filename).map((file) => ({ ...file, diagnostic })),
  );
  const byFile = new Map<string, { full: string; diagnostics: OxlintDiagnostic[] }>();
  for (const { filePath, full, diagnostic } of located) {
    const entry = byFile.get(filePath) ?? { full, diagnostics: [] };
    entry.diagnostics.push({ ...diagnostic, filename: filePath });
    byFile.set(filePath, entry);
  }
  return [...byFile].map(([filePath, { full, diagnostics }]) =>
    fileResult({ filePath, full, fileDiagnostics: distinctDiagnostics(diagnostics), naming }),
  );
}

function fileResult({
  filePath,
  full,
  fileDiagnostics,
  naming,
}: {
  readonly filePath: string;
  readonly full: string;
  readonly fileDiagnostics: readonly OxlintDiagnostic[];
  readonly naming: Naming;
}): LintResult {
  const bytes = readFileSync(full);
  const locate = byteLocator(bytes);
  const neutralized = naming.neutralized.get(filePath) ?? new Set<string>();
  return {
    filePath,
    messages: fileDiagnostics
      .filter((diagnostic) => !isPrivateKeywordMember(diagnostic, bytes))
      .map((diagnostic) => eslintMessage(diagnostic, naming, locate))
      .filter((message) => !isNeutralizerWhitespace(message, neutralized)),
  };
}

/**
 * ESLint's `no-unused-private-class-members` reads only `#` members. oxlint's also reports TypeScript's `private`
 * ones, which the typescript-eslint rule of the same name reports too.
 */
function isPrivateKeywordMember({ code, labels }: OxlintDiagnostic, bytes: Buffer): boolean {
  return code === PRIVATE_MEMBERS_CODE && bytes[labels?.[0]?.span.offset ?? 0] !== HASH;
}

const TSCONFIG_REJECTED =
  'oxlint rejected the tsconfig nitpicker derives from the project tsconfig, so it ran no type-aware lint rule';

/** Whether a pass failed on the project's tsconfig, which every type-aware linter rejects. */
export function isTsconfigRejection(error: unknown): boolean {
  return messageOf(error).startsWith(TSCONFIG_REJECTED);
}

function rejectTsconfigErrors(stage: string, diagnostics: readonly OxlintDiagnostic[]): void {
  const rejections = diagnostics
    .filter((diagnostic) => diagnostic.code === TSCONFIG_ERROR_CODE)
    .map((diagnostic) => `${diagnostic.message} ${diagnostic.help ?? ''}`.trim())
    .map((text) => withoutStage(text, stage).replace(/\.$/u, ''));
  if (rejections.length === 0) {
    return;
  }
  throw troubleshootingError(
    [
      `${TSCONFIG_REJECTED}: ${[...new Set(rejections)].join('; ')}.`,
      'If `npx tsc --noEmit` accepts the project tsconfig, report this to nitpicker,',
      'or lint with ESLint: "tools": { "eslint": { "engine": "eslint" } }.',
    ].join(' '),
    TROUBLESHOOTING_ANCHORS.typescriptConfigUnreadable,
  );
}

function withoutStage(text: string, stage: string): string {
  return [stage, stage.replaceAll('\\', '/')].reduce(
    (current, prefix) => current.replaceAll(`${prefix}/`, '').replaceAll(`${prefix}\\`, ''),
    text,
  );
}

function distinctDiagnostics(diagnostics: readonly OxlintDiagnostic[]): OxlintDiagnostic[] {
  const seen = new Set<string>();
  return diagnostics.filter((diagnostic) => {
    const key = JSON.stringify([
      diagnostic.filename,
      diagnostic.code,
      diagnostic.labels?.[0]?.span.offset,
    ]);
    if (seen.has(key)) {
      return false;
    }
    seen.add(key);
    return true;
  });
}

function isNeutralizerWhitespace(message: LintMessage, neutralized: ReadonlySet<string>): boolean {
  return (
    message.ruleId === IRREGULAR_WHITESPACE_RULE &&
    neutralized.has(`${String(message.line)}:${String(message.column)}`)
  );
}

function isIgnoredDiagnostic(diagnostic: OxlintDiagnostic): boolean {
  return diagnostic.code === undefined && diagnostic.message.startsWith('Unused oxlint-');
}

function isUnusedEslintDirective(diagnostic: OxlintDiagnostic): boolean {
  return diagnostic.code === undefined && diagnostic.message.startsWith('Unused eslint-');
}

function reportedPosition(diagnostic: OxlintDiagnostic, locate: Locate): ReportedPosition {
  const span = diagnostic.labels?.[0]?.span ?? { offset: 0, length: 0 };
  const start = locate(span.offset);
  const end = locate(span.offset + span.length);
  return { line: start.line, column: start.column, endLine: end.line, endColumn: end.column };
}

function eslintMessage(diagnostic: OxlintDiagnostic, naming: Naming, locate: Locate): LintMessage {
  const position = reportedPosition(diagnostic, locate);
  const key = reportedRuleKey(diagnostic.code);
  if (isUnusedEslintDirective(diagnostic)) {
    return { ruleId: undefined, message: diagnostic.message, severity: 1, ...position };
  }
  if (key === undefined) {
    return { fatal: true, message: diagnostic.message, severity: 2, ...position };
  }
  const ruleId = naming.ruleNames.get(key);
  if (ruleId === undefined && COMPILER_ERROR_CODE.test(String(diagnostic.code))) {
    const message = `${String(diagnostic.code)}: ${diagnostic.message}`;
    return { fatal: true, message, severity: 2, ...position };
  }
  if (ruleId === undefined) {
    throw new UnmappedDiagnosticError(
      `oxlint reported ${String(diagnostic.code)}: ${diagnostic.message} ${diagnostic.help ?? ''}`.trim(),
    );
  }
  const message = withoutSentinelHint(configuredMessage(diagnostic, ruleId));
  return {
    ruleId,
    messageId: naming.messageIdOf(ruleId, message),
    message,
    severity: 2,
    ...position,
  };
}

function configuredMessage(diagnostic: OxlintDiagnostic, ruleId: string): string {
  const carriesMessage = MESSAGE_IN_HELP_RULES.has(ruleId) && diagnostic.help !== undefined;
  return carriesMessage ? `${diagnostic.message} ${diagnostic.help}` : diagnostic.message;
}

export function withoutSentinelHint(message: string): string {
  return message.replace(SENTINEL_HINT, '');
}

export function byteLocator(bytes: Buffer): Locate {
  const lineStarts = [hasByteOrderMark(bytes) ? BYTE_ORDER_MARK.length : 0];
  for (const index of bytes.keys()) {
    const breakLength = lineBreakLengthAt(bytes, index);
    if (breakLength > 0) {
      lineStarts.push(index + breakLength);
    }
  }
  return (offset) => {
    const lineIndex = lastLineStartAtOrBefore(lineStarts, offset);
    const prefix = bytes.subarray(lineStarts[lineIndex], offset).toString('utf8');
    return { line: lineIndex + 1, column: prefix.length + 1 };
  };
}

function hasByteOrderMark(bytes: Buffer): boolean {
  return startsAt(bytes, 0, BYTE_ORDER_MARK);
}

function lineBreakLengthAt(bytes: Buffer, index: number): number {
  if (bytes[index] === LINE_FEED) {
    return 1;
  }
  if (bytes[index] === CARRIAGE_RETURN) {
    return bytes[index + 1] === LINE_FEED ? 0 : 1;
  }
  if (bytes[index] !== SEPARATOR_LEAD_BYTE) {
    return 0;
  }
  const separator = UNICODE_SEPARATORS.find((encoded) => startsAt(bytes, index, encoded));
  return separator === undefined ? 0 : separator.length;
}

function startsAt(bytes: Buffer, index: number, expected: Buffer): boolean {
  return bytes.subarray(index, index + expected.length).equals(expected);
}

function lastLineStartAtOrBefore(lineStarts: readonly number[], offset: number): number {
  return lineStarts.findLastIndex((lineStart) => lineStart <= offset);
}
