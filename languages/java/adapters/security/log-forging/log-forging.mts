import { numberOr } from '../../../../../shared/values/readers.mts';
import { sourceTextReader } from '../../reporting/function-locator.mts';
import type { SarifLog, SarifResult } from '../../jpa/jpa-types.mts';
import {
  logsInput,
  sourceFacts,
  sourceMethodName,
  type SourceFacts,
} from './evidence/input-evidence.mts';
import { projectEnums } from '../types/project-enums.mts';
import { loggedValues, type Logged } from './logged-values.mts';
import { logsJson } from './json-logs.mts';

const PATTERN = 'CRLF_INJECTION_LOGS';
const WARNING = 'warning';
const NOTE = 'note';
const TRACED_LEVELS = new Set(['error', WARNING]);
const JSON_NOTE =
  ' This project writes log events through a JSON encoder, which escapes line breaks, so a forged line only' +
  ' shows in an appender that writes plain text.';

const MESSAGE_NOTE =
  " Only a caught exception's text is logged here, which the code that throws it writes. Log the exception as" +
  ' the last argument, not through getMessage().';

type Options = {
  readonly projectRoot: string;
  readonly resourceRoots: readonly string[];
  readonly sourceRoots?: readonly string[];
};
type Reader = (file: string) => SourceFacts | undefined;
type Sources = { readonly read: Reader; readonly isEnum: (name: string) => boolean };

function qualifiedNameOf(result: SarifResult): string | undefined {
  return result.locations?.[0]?.logicalLocations?.[0]?.fullyQualifiedName;
}

function methodName(result: SarifResult): string | undefined {
  const parts = qualifiedNameOf(result)?.replace(/\(.*$/u, '').split('.') ?? [];
  const name = parts.pop();
  const className = parts.pop()?.split('$').at(-1) ?? '';
  return name === undefined || name === '' ? undefined : sourceMethodName(name, className);
}

function lineOf(result: SarifResult): number {
  const region = result.locations?.[0]?.physicalLocation?.region;
  return numberOr(
    typeof region === 'object' && region !== null ? Reflect.get(region, 'startLine') : 0,
    0,
  );
}

export function uriOf(result: SarifResult): string | undefined {
  return result.locations?.[0]?.physicalLocation?.artifactLocation?.uri;
}

function readsInput(result: SarifResult, read: Reader): boolean {
  const uri = uriOf(result);
  const method = methodName(result);
  const facts = uri === undefined ? undefined : read(uri);
  return facts !== undefined && method !== undefined && logsInput(facts, method, lineOf(result));
}

function valuesOf(result: SarifResult, { read, isEnum }: Sources): Logged {
  const uri = uriOf(result);
  const facts = uri?.endsWith('.java') === true ? read(uri) : undefined;
  return facts === undefined
    ? 'unknown'
    : loggedValues({ view: facts.view, isEnum }, lineOf(result));
}

function noted(result: SarifResult, note: string): SarifResult {
  const text = result.message?.text ?? '';
  return { ...result, level: NOTE, message: { ...result.message, text: `${text}${note}` } };
}

function traced(result: SarifResult, sources: Sources, json: boolean): SarifResult | undefined {
  const values = valuesOf(result, sources);
  if (values === 'safe') {
    return undefined;
  }
  if (values === 'messages') {
    return noted(result, MESSAGE_NOTE);
  }
  const level = typeof result['level'] === 'string' ? result['level'] : WARNING;
  const kept = TRACED_LEVELS.has(level) || readsInput(result, sources.read);
  if (!kept) {
    return undefined;
  }
  return json
    ? noted(result, JSON_NOTE)
    : { ...result, level: TRACED_LEVELS.has(level) ? level : WARNING };
}

function keptRows(result: SarifResult, sources: Sources, json: boolean): SarifResult[] {
  if (result.ruleId !== PATTERN) {
    return [result];
  }
  const kept = traced(result, sources, json);
  return kept === undefined ? [] : [kept];
}

function cachedReader(projectRoot: string): Reader {
  const text = sourceTextReader(projectRoot);
  const facts = new Map<string, SourceFacts | undefined>();
  return function read(file) {
    if (!facts.has(file)) {
      const source = text(file);
      facts.set(file, source === undefined ? undefined : sourceFacts(source));
    }
    return facts.get(file);
  };
}

/**
 * find-sec-bugs gives a log argument it traced from a request as a warning and any other as a note; its taint is
 * lost on invokedynamic concatenation, body getters and jakarta reads. A note whose statement logs a value the
 * source shows comes from a request or a message becomes a warning; the other notes are dropped. When the project
 * logs only JSON, every row stays a note and says so. A statement that logs only numbers, enums, ids, times and
 * status codes is dropped, and one that otherwise logs only messages of exceptions that do not echo input is a note.
 */
export function withTracedLogForging(
  log: SarifLog,
  { projectRoot, resourceRoots, sourceRoots = [] }: Options,
): SarifLog {
  const runs = log.runs ?? [];
  if (!runs.some((run) => (run.results ?? []).some((result) => result.ruleId === PATTERN))) {
    return log;
  }
  const sources = {
    read: cachedReader(projectRoot),
    isEnum: projectEnums(projectRoot, sourceRoots),
  };
  const json = logsJson(projectRoot, resourceRoots);
  return {
    ...log,
    runs: runs.map((run) => ({
      ...run,
      results: (run.results ?? []).flatMap((result) => keptRows(result, sources, json)),
    })),
  };
}
