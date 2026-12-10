import type { EngineFinding } from '../../../../../../shared/engine/engine-rows.mts';
import { byteLocator, withoutSentinelHint } from '../../oxlint-diagnostics.mts';
import type { LintMessage } from '../../plan/oxlint-shapes.mts';
import { type DisableInterval, type Span, disableIntervals } from './disable-directives.mts';
import { directiveChunks, suppressed, unusedDirectives } from './disable-usage.mts';

export type StagedSource = { readonly file: string; readonly bytes: Buffer; readonly text: string };

export type ReplayNaming = {
  readonly oxlintName: (ruleId: string) => string;
  readonly messageIdOf: (ruleId: string, text: string) => string | undefined;
};

type Located = { readonly finding: EngineFinding; readonly span: Span };

type Directives = { readonly intervals: readonly DisableInterval[]; readonly used: Set<number> };

const BYTE_ORDER_MARK = '\uFEFF';
const LINE_BREAK = /\r\n|[\r\n\u2028\u2029]/gu;
const UNUSED_DISABLE = 'Unused eslint-disable directive';

function lineStarts(text: string): number[] {
  return [0, ...[...text.matchAll(LINE_BREAK)].map((match) => match.index + match[0].length)];
}

function bodyOf(text: string): string {
  return text.startsWith(BYTE_ORDER_MARK) ? text.slice(1) : text;
}

function offsetOf(starts: readonly number[], line: number, column: number): number | undefined {
  const start = starts[line - 1];
  return start === undefined ? undefined : start + column - 1;
}

function spanOf(
  finding: EngineFinding,
  starts: readonly number[],
  length: number,
): Span | undefined {
  const start = offsetOf(starts, finding.line, finding.column);
  const end =
    finding.end === undefined ? start : offsetOf(starts, finding.end.line, finding.end.column);
  if (
    start === undefined ||
    end === undefined ||
    start < 0 ||
    start > length ||
    end < 0 ||
    end > length
  ) {
    return undefined;
  }
  return { start, end: Math.max(end, start) };
}

function byteOffsets(source: StagedSource): (offset: number) => number {
  const body = bodyOf(source.text);
  const shift = body.length === source.text.length ? 0 : Buffer.byteLength(BYTE_ORDER_MARK);
  return (offset) => shift + Buffer.byteLength(body.slice(0, offset));
}

function positioned(source: StagedSource): Place {
  const locate = byteLocator(source.bytes);
  const toBytes = byteOffsets(source);
  return ({ start, end }) => {
    const from = locate(toBytes(start));
    const to = locate(toBytes(end));
    return { line: from.line, column: from.column, endLine: to.line, endColumn: to.column };
  };
}

function hasDirectives(text: string): boolean {
  return text.includes('eslint-') || text.includes('oxlint-');
}

function isUnusedDisable(message: LintMessage): boolean {
  return message.ruleId === undefined && message.message.startsWith(UNUSED_DISABLE);
}

function positionKey({ line, column }: Pick<LintMessage, 'line' | 'column'>): string {
  return `${String(line)}:${String(column)}`;
}

function reportKey(message: Pick<LintMessage, 'line' | 'column' | 'message'>): string {
  return `${positionKey(message)} ${message.message}`;
}

/** Which intervals oxlint used, read back from the unused-directive reports it gave the file. */
function oxlintUsed(
  intervals: readonly DisableInterval[],
  reported: ReadonlySet<string>,
  place: Place,
): Set<number> {
  const used = new Set<number>();
  for (const chunk of directiveChunks(intervals)) {
    const [whole] = unusedDirectives(intervals, chunk, new Set());
    if (
      whole !== undefined &&
      chunk.length > 1 &&
      reported.has(reportKey({ ...place(whole.span), message: whole.message }))
    ) {
      continue;
    }
    for (const index of chunk) {
      const others = new Set(chunk.filter((other) => other !== index));
      const alone = unusedDirectives(intervals, chunk, others).every(({ message, span }) =>
        reported.has(reportKey({ ...place(span), message })),
      );
      if (!alone) used.add(index);
    }
  }
  return used;
}

type Place = (span: Span) => Pick<LintMessage, 'line' | 'column' | 'endLine' | 'endColumn'>;

function unusedMessages(
  directives: readonly { readonly message: string; readonly span: Span }[],
  place: Place,
): LintMessage[] {
  return directives
    .filter(({ message }) => message.startsWith(UNUSED_DISABLE))
    .map(({ message, span }) => ({ ruleId: undefined, message, severity: 1, ...place(span) }));
}

function withReplayUse(
  { intervals, used }: Directives,
  reported: readonly LintMessage[],
  place: Place,
): LintMessage[] {
  const keys = new Set(reported.filter(isUnusedDisable).map(reportKey));
  const before = oxlintUsed(intervals, keys, place);
  const after = new Set([...before, ...used]);
  const changed = directiveChunks(intervals).filter((chunk) =>
    chunk.some((index) => after.has(index) && !before.has(index)),
  );
  const dropped = new Set(
    changed.flatMap((chunk) =>
      unusedMessages(unusedDirectives(intervals, chunk, before), place).map(reportKey),
    ),
  );
  const kept = reported.filter(
    (message) => !(isUnusedDisable(message) && dropped.has(reportKey(message))),
  );
  const taken = new Set(kept.filter(isUnusedDisable).map(positionKey));
  const added = changed
    .flatMap((chunk) => unusedMessages(unusedDirectives(intervals, chunk, after), place))
    .filter((message) => !taken.has(positionKey(message)) && taken.add(positionKey(message)));
  return [...kept, ...added];
}

function replayedFinding(
  { finding, span }: Located,
  { naming, place }: { readonly naming: ReplayNaming; readonly place: Place },
): LintMessage {
  const message = withoutSentinelHint(finding.message);
  return {
    ruleId: finding.rule,
    messageId: naming.messageIdOf(finding.rule, message),
    message,
    severity: 2,
    ...place(span),
  };
}

/**
 * The messages oxlint would have given a file if it had replayed the engine's rows through its
 * JavaScript plugin host: each row is turned off by the file's disable directives as oxlint turns
 * off a plugin report, rows of one rule at one start are kept once, and the unused-directive
 * reports oxlint already gave the file are corrected for the directives the rows used.
 */
export function replayedMessages(
  source: StagedSource,
  {
    rows,
    reported,
    naming,
  }: {
    readonly rows: readonly EngineFinding[];
    readonly reported: readonly LintMessage[];
    readonly naming: ReplayNaming;
  },
): LintMessage[] {
  const body = bodyOf(source.text);
  const starts = lineStarts(body);
  const place = positioned(source);
  const toBytes = byteOffsets(source);
  const directives: Directives | undefined = hasDirectives(body)
    ? { intervals: disableIntervals(body, source.file), used: new Set() }
    : undefined;
  const seen = new Set<string>();
  const kept: Located[] = [];
  for (const finding of rows) {
    const span = spanOf(finding, starts, body.length);
    const ruleName = naming.oxlintName(finding.rule);
    const key = `${finding.rule} ${String(span === undefined ? -1 : toBytes(span.start))}`;
    if (
      span === undefined ||
      (directives !== undefined &&
        suppressed(directives.intervals, directives.used, { ruleName, span })) ||
      seen.has(key)
    ) {
      continue;
    }
    seen.add(key);
    kept.push({ finding, span });
  }
  const adjusted =
    directives === undefined || directives.used.size === 0
      ? reported
      : withReplayUse(directives, reported, place);
  return [...adjusted, ...kept.map((located) => replayedFinding(located, { naming, place }))];
}
