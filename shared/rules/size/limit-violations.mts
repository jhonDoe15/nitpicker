import {
  FUNCTION_STRUCTURE_LIMITS,
  GREW_MESSAGES,
  HELD_MESSAGES,
  MESSAGES,
  messageFields,
  renderMessage,
} from '../../policy.mts';
import { allowedFormField, definedField } from '../../messages/messages.mts';
import { type OccurrenceCounter, hash, positiveInteger } from '../finding-parts.mts';
import { exceptionRoute } from '../../exceptions/rule-names.mts';
import type { Finding } from '../../values/findings.mts';
import { required } from '../../values/required.mts';
import { numberOr, optionalText, textOf } from '../../values/readers.mts';

export type Hints = Readonly<Record<string, string | undefined>>;
export type MessageOptions = { readonly hints: Hints };

export type Entry = {
  readonly file?: unknown;
  readonly name?: unknown;
  readonly start?: unknown;
  readonly end?: unknown;
  readonly sourceHash?: unknown;
  readonly anchorHash?: unknown;
  readonly declarationHash?: unknown;
  readonly numberedAmongSameSource?: unknown;
  readonly [metric: string]: unknown;
};

type LimitFindingInput = {
  readonly analyzerName: string;
  readonly entry: Entry;
  readonly metricName: string;
  readonly limit: number;
  readonly ruleId: string;
  readonly occurrence: number;
  readonly sourceHash: string;
  readonly hint: string | undefined;
};

function templateOf(messages: object, key: string): string {
  return required(optionalText(Reflect.get(messages, key)), `message template for ${key}`);
}

function structureMessage(metricName: string): typeof MESSAGES.functionStructure {
  if (metricName === 'maxControlNesting') {
    return MESSAGES.functionControlNesting;
  }
  if (metricName === 'complexity') {
    return MESSAGES.functionComplexity;
  }
  return metricName === 'statements' ? MESSAGES.functionStatements : MESSAGES.functionStructure;
}

function withHint(message: string, hint: string | undefined): string {
  if (hint === undefined) {
    return message;
  }
  return message.endsWith('.') ? `${message} ${hint}` : `${message}. ${hint}`;
}

function limitFinding({
  analyzerName,
  entry,
  metricName,
  limit,
  ruleId,
  occurrence,
  sourceHash,
  hint,
}: LimitFindingInput): Finding {
  const name = textOf(entry.name);
  const route = exceptionRoute({
    rule: ruleId,
    path: textOf(entry.file),
    function: name,
    name: undefined,
    key: undefined,
  });
  const values = { name, value: numberOr(entry[metricName], Number.NaN), limit, base: '{base}' };
  const shown = messageFields(structureMessage(metricName), { ...values, metric: metricName });
  const worse = messageFields(templateOf(GREW_MESSAGES, metricName), values);
  return {
    tool: analyzerName,
    rule: ruleId,
    path: textOf(entry.file),
    identity: `function:${name}:occurrence:${String(occurrence)}:source:${sourceHash}`,
    message: withHint(withHint(textOf(shown['message']), hint), route),
    ...allowedFormField(shown['allowedForm'], hint),
    classification: 'enforceable',
    symbol: name,
    ratchet: {
      key: `function:${name}:occurrence:${String(occurrence)}:${metricName}`,
      value: entry[metricName],
      worseMessage: withHint(textOf(worse['message']), route),
      ...definedField('worseAllowedForm', worse['allowedForm']),
      heldMessage: renderMessage(templateOf(HELD_MESSAGES, metricName), values),
      ...(typeof entry.declarationHash === 'string'
        ? {
            declarationKey: `function:${name}:declaration:${textOf(entry.declarationHash)}:${metricName}`,
          }
        : {}),
    },
    ...(typeof entry.anchorHash === 'string'
      ? { anchor: { key: `function:${metricName}:text:${entry.anchorHash}` } }
      : {}),
    ...locationOf(entry),
  };
}

function locationOf({ start }: Entry): { location?: { line: number } } {
  const line = positiveInteger(start);
  return line === undefined ? {} : { location: { line } };
}

type Numbering = {
  readonly occurrence: number;
  readonly nextViolation: OccurrenceCounter;
};

type LimitViolations = {
  readonly analyzerName: string;
  readonly entry: Entry;
  readonly numbering: Numbering;
  readonly messageOptions: MessageOptions;
  readonly linesReportedOutside: boolean;
};

const FIXED_BY_API = 'parameters';
const FIXED_SIGNATURES = ['override', 'boundParameters', 'derivedQuery', 'fixedByType'];

function signatureFixedByApi(entry: Entry): boolean {
  return FIXED_SIGNATURES.some((flag) => entry[flag] === true);
}

function isExcused(
  metricName: string,
  { entry, linesReportedOutside }: Pick<LimitViolations, 'entry' | 'linesReportedOutside'>,
): boolean {
  return (
    (metricName === 'lines' && linesReportedOutside) ||
    (metricName !== FIXED_BY_API && entry['declaration'] === true) ||
    (metricName === FIXED_BY_API && signatureFixedByApi(entry))
  );
}

function violationOccurrence(
  entry: Entry,
  {
    metricName,
    sourceHash,
    numbering,
  }: { readonly metricName: string; readonly sourceHash: string; readonly numbering: Numbering },
): number {
  return entry.numberedAmongSameSource === true
    ? numbering.nextViolation(
        `${textOf(entry.file)}\0${textOf(entry.name)}\0${metricName}\0${sourceHash}`,
      )
    : numbering.occurrence;
}

export function isOverLimit(entry: Entry): boolean {
  return Object.entries(FUNCTION_STRUCTURE_LIMITS).some(
    ([metricName, { limit }]) => numberOr(entry[metricName], 0) > limit,
  );
}

function sourceHashOf(entry: Entry): string {
  return textOf(
    entry.sourceHash ?? hash(`${textOf(entry.file)}:${textOf(entry.start)}:${textOf(entry.end)}`),
  );
}

export function limitViolations({
  analyzerName,
  entry,
  numbering,
  messageOptions: { hints },
  linesReportedOutside,
}: LimitViolations): Finding[] {
  return Object.entries(FUNCTION_STRUCTURE_LIMITS).flatMap(([metricName, { limit, ruleId }]) => {
    const metricValue = entry[metricName];
    if (
      typeof metricValue !== 'number' ||
      metricValue <= limit ||
      isExcused(metricName, { entry, linesReportedOutside })
    ) {
      return [];
    }
    const sourceHash = sourceHashOf(entry);
    return [
      limitFinding({
        analyzerName,
        entry,
        metricName,
        limit,
        ruleId,
        occurrence: violationOccurrence(entry, { metricName, sourceHash, numbering }),
        sourceHash,
        hint: hints[metricName],
      }),
    ];
  });
}
