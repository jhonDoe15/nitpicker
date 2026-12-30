import { appendAll } from '../lists/lists.mts';
import { recordsMetrics } from '../head-policy.mts';
import { FUNCTION_STRUCTURE_LIMITS } from '../policy.mts';
import { metricFindings, occurrenceCounter, summaryMetrics } from './finding-parts.mts';
import { insideLongFunction } from './size/nested-lines.mts';
import {
  limitViolations,
  type Entry,
  type Hints,
  type MessageOptions,
} from './size/limit-violations.mts';
import type { Finding } from '../values/findings.mts';
import { fieldOf, fieldsOf, listOf, readFieldsOf, textOf } from '../values/readers.mts';

const METADATA_FIELDS = new Set([
  'file',
  'name',
  'sourceHash',
  'anchorHash',
  'declarationHash',
  'numberedAmongSameSource',
  'start',
  'end',
]);

export function evaluateStructure(
  report: unknown,
  analyzerName: string,
  { hints = {} }: { readonly hints?: Hints } = {},
): Finding[] {
  const findings = summaryMetrics(analyzerName, fieldsOf(fieldOf(report, 'summary')), 'structure');
  for (const [kind, values] of Object.entries(fieldsOf(fieldOf(report, 'distributions')))) {
    for (const [percentile, value] of Object.entries(fieldsOf(values))) {
      appendAll(
        findings,
        metricFindings({
          analyzerName,
          rule: 'distribution',
          path: '.',
          identity: `${kind}:${percentile}`,
          message: `${percentile} ${kind}`,
          metricName: `${kind}.${percentile}`,
          value,
        }),
      );
    }
  }
  const functions = listOf(fieldOf(report, 'functions'));
  addEntries(findings, {
    analyzerName,
    entries: functions,
    kind: 'function',
    messageOptions: { hints },
  });
  const classes = listOf(fieldOf(report, 'classes'));
  addEntries(findings, {
    analyzerName,
    entries: classes,
    kind: 'class',
    messageOptions: { hints },
  });
  return findings;
}

type EntryBatch = {
  readonly analyzerName: string;
  readonly entries: readonly unknown[];
  readonly kind: string;
  readonly messageOptions: MessageOptions;
};

type EntryMetrics = {
  readonly analyzerName: string;
  readonly kind: string;
  readonly entry: Entry;
  readonly occurrence: number;
};

function addEntryMetrics(
  findings: Finding[],
  { analyzerName, kind, entry, occurrence }: EntryMetrics,
): void {
  if (!recordsMetrics()) {
    return;
  }
  const name = textOf(entry.name);
  for (const [metricName, value] of Object.entries(entry)) {
    if (METADATA_FIELDS.has(metricName)) {
      continue;
    }
    appendAll(
      findings,
      metricFindings({
        analyzerName,
        rule: `${kind}-structure`,
        path: textOf(entry.file),
        identity: `${kind}:${name}:occurrence:${String(occurrence)}:${metricName}`,
        message: `${metricName} for ${name}`,
        metricName,
        value,
        symbol: entry.name,
        line: entry.start,
      }),
    );
  }
}

function addEntries(
  findings: Finding[],
  { analyzerName, entries, kind, messageOptions }: EntryBatch,
): void {
  const nextOccurrence = occurrenceCounter();
  const nextViolation = occurrenceCounter();
  const read: readonly Entry[] = entries.map((item) => readFieldsOf(item));
  const isInsideLong = insideLongFunction(read, FUNCTION_STRUCTURE_LIMITS.lines.limit);
  for (const entry of read) {
    const occurrence = nextOccurrence(`${textOf(entry.file)}\0${textOf(entry.name)}`);
    if (kind === 'function') {
      appendAll(
        findings,
        limitViolations({
          analyzerName,
          entry,
          linesReportedOutside: isInsideLong(entry),
          numbering: { occurrence, nextViolation },
          messageOptions,
        }),
      );
    }
    addEntryMetrics(findings, { analyzerName, kind, entry, occurrence });
  }
}
