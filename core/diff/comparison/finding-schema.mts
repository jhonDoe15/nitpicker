import { hasField } from '../../../shared/values/readers.mts';
import { normalizeGitPath } from '../git/normalize.mts';
import { LABELS } from '../../labels/taxonomy.mts';
import { parseFix } from './schema/fix-field.mts';
import { parseNotRunFields } from './schema/not-run-fields.mts';
import { parseRatchet } from './schema/ratchet-field.mts';
import { parseRunNotes } from './run-notes/run-notes.mts';
import { parseEntryList } from './run-notes/entry-list.mts';
import {
  finiteNumber,
  isRecord,
  normalizeFindingPath,
  positiveInteger,
  requiredRecord,
  requiredString,
} from './schema/values.mts';
import { withoutAnsi } from '../../../shared/messages/terminal/terminal-text.mts';

import { expandMetricFindings } from '../../../shared/report-output/metric-groups.mts';
import { adviceProblems } from '../../../shared/messages/advice/finding-advice.mts';
import { routeFields } from '../../../shared/messages/exception-sentence.mts';
import type {
  Advice,
  Anchor,
  Metric,
  ParsedReport,
  TrackedFinding,
} from './model/finding-types.mts';
import type { Finding } from '../../../shared/values/findings.mts';
import type { Cause, CauseUnit } from '../../../shared/rules/stability/stability-types.mts';

const CLASSIFICATIONS = new Set(['enforceable', 'descriptive', 'tool-error']);
const HTTP_URL = /^https?:\/\/\S+$/u;
const MODULE_IMPORT_FIELDS = new Set(['from', 'to']);

export function parseAnalyzerReport(value: unknown, analyzerName: string): ParsedReport {
  if (!(isRecord(value) && Array.isArray(value['findings']))) {
    throw new TypeError(`${analyzerName} output must contain a findings array`);
  }

  return {
    findings: expandMetricFindings(value['findings']).map((finding, index) =>
      parseFinding(finding, `${analyzerName} findings[${String(index)}]`),
    ),
    ...parseModuleImports(value['moduleImports'], `${analyzerName} moduleImports`),
    ...parseRunNotes(value['runNotes'], `${analyzerName} runNotes`),
    ...parseUnanswered(value['unanswered'], `${analyzerName} unanswered`),
  };
}

function parseUnanswered(value: unknown, context: string): { unanswered?: string[] } {
  return value === undefined ? {} : { unanswered: parseTokens(value, context) };
}

function parseModuleImports(
  value: unknown,
  context: string,
): { moduleImports?: { from: string; to: string }[] } {
  const moduleImports = parseEntryList(value, context, {
    fields: MODULE_IMPORT_FIELDS,
    read: (entry, where) => ({
      from: normalizeFindingPath(requiredString(entry['from'], `${where}.from`), `${where}.from`),
      to: normalizeFindingPath(requiredString(entry['to'], `${where}.to`), `${where}.to`),
    }),
  });
  return moduleImports === undefined ? {} : { moduleImports };
}

export function parseFinding(value: unknown, context = 'finding'): TrackedFinding {
  if (!isRecord(value)) {
    throw new TypeError(`${context} must be an object`);
  }

  const tool = requiredString(value['tool'], `${context}.tool`);
  const rule = requiredString(value['rule'], `${context}.rule`);
  const findingPath = normalizeFindingPath(
    requiredString(value['path'], `${context}.path`),
    `${context}.path`,
  );
  const identity = requiredString(value['identity'], `${context}.identity`);
  const message = withoutAnsi(requiredString(value['message'], `${context}.message`));
  const classification = requiredString(value['classification'], `${context}.classification`);
  if (!CLASSIFICATIONS.has(classification)) {
    throw new TypeError(`${context}.classification is not supported: ${classification}`);
  }

  const finding: Finding = {
    tool,
    rule,
    path: findingPath,
    identity,
    message,
    classification,
  };

  return {
    ...finding,
    ...parseOptionalFields(value, classification, context),
    ...parseAdvice(value, message, context),
  };
}

const OPTIONAL_PARSERS: Readonly<Record<string, (value: unknown, context: string) => unknown>> = {
  symbol: requiredString,
  location: parseLocation,
  ratchet: parseRatchet,
  tokens: parseTokens,
  labels: parseLabels,
  anchor: parseAnchor,
  helpUri: parseHelpUri,
  cause: parseCause,
  fix: parseFix,
};

function parseOptionalFields(
  value: Readonly<Record<string, unknown>>,
  classification: string,
  context: string,
): Record<string, unknown> {
  const fields: Record<string, unknown> = {};
  for (const [name, parse] of Object.entries(OPTIONAL_PARSERS)) {
    if (hasField(value, name)) {
      fields[name] = parse(value[name], `${context}.${name}`);
    }
  }
  if (value['metric'] !== undefined) {
    if (classification !== 'descriptive') {
      throw new TypeError(`${context}.metric requires descriptive classification`);
    }
    fields['metric'] = parseMetric(value['metric'], `${context}.metric`);
  }
  return { ...fields, ...parseNotRunFields(value, classification, context) };
}

function parseAdvice(
  value: Readonly<Record<string, unknown>>,
  message: string,
  context: string,
): Advice {
  const advice: Advice = {
    ...(value['allowedForm'] === undefined
      ? {}
      : {
          allowedForm: requiredString(value['allowedForm'], `${context}.allowedForm`),
        }),
    ...(value['exception'] === undefined && value['exceptionList'] === undefined
      ? routeFields(message)
      : { exception: value['exception'], exceptionList: value['exceptionList'] }),
  };
  const [problem] = adviceProblems({
    message,
    allowedForm: advice.allowedForm,
    exception: advice.exception,
    exceptionList: advice.exceptionList,
  });
  if (problem !== undefined) {
    throw new TypeError(
      `${context} (${String(value['tool'])} ${String(value['rule'])} in ${String(value['path'])}): ${problem}`,
    );
  }
  return advice;
}

function parseLocation(
  value: unknown,
  context: string,
): { line: number; column?: number; endLine?: number } {
  if (!isRecord(value)) {
    throw new TypeError(`${context} must be an object`);
  }
  const line = positiveInteger(value['line'], `${context}.line`);
  const location: { line: number; column?: number; endLine?: number } = { line };
  if (value['column'] !== undefined) {
    location.column = positiveInteger(value['column'], `${context}.column`);
  }
  if (value['endLine'] !== undefined) {
    location.endLine = positiveInteger(value['endLine'], `${context}.endLine`);
  }
  return location;
}

function parseMetric(input: unknown, context: string): Metric {
  const value = requiredRecord(input, context);
  const metricValue = finiteNumber(value['value'], `${context}.value`);
  return {
    name: requiredString(value['name'], `${context}.name`),
    value: metricValue,
  };
}

function parseAnchorKeys(
  value: Readonly<Record<string, unknown>>,
  context: string,
): Pick<Anchor, 'key' | 'otherKeys' | 'moveKey'> {
  const { key, otherKeys, moveKey } = value;
  return {
    key: requiredString(key, `${context}.key`),
    ...(otherKeys === undefined
      ? {}
      : { otherKeys: parseTokens(otherKeys, `${context}.otherKeys`) }),
    ...(moveKey === undefined ? {} : { moveKey: requiredString(moveKey, `${context}.moveKey`) }),
  };
}

function parseAnchor(value: unknown, context: string): Anchor {
  if (!isRecord(value)) {
    throw new TypeError(`${context} must be an object`);
  }
  const anchor: Anchor & { requireUnchangedLine?: true } = parseAnchorKeys(value, context);
  const { requireUnchangedLine } = value;
  if (requireUnchangedLine !== undefined) {
    if (typeof requireUnchangedLine !== 'boolean') {
      throw new TypeError(`${context}.requireUnchangedLine must be a boolean`);
    }
    if (requireUnchangedLine) {
      anchor.requireUnchangedLine = true;
    }
  }
  return anchor;
}

function parseHelpUri(value: unknown, context: string): string {
  const uri = requiredString(value, context);
  if (!HTTP_URL.test(uri)) {
    throw new TypeError(`${context} must be an http or https URL`);
  }
  return uri;
}

function parseTokens(value: unknown, context: string): string[] {
  if (!Array.isArray(value)) {
    throw new TypeError(`${context} must be an array`);
  }
  return value.map((token: unknown, index: number) =>
    requiredString(token, `${context}[${String(index)}]`),
  );
}

function parseLabels(value: unknown, context: string): string[] {
  const labels = parseTokens(value, context);
  const unknown = labels.find((label) => !LABELS.includes(label));
  if (unknown !== undefined) {
    throw new TypeError(`${context} has "${unknown}", which is no label; use ${LABELS.join(', ')}`);
  }
  return labels;
}

function parseCause(value: unknown, context: string): Cause {
  if (!(isRecord(value) && Array.isArray(value['units']))) {
    throw new TypeError(`${context} must be { folders, units }`);
  }
  return {
    folders: causePaths(value['folders'], `${context}.folders`),
    units: value['units'].map((entry: unknown, index: number) =>
      parseCauseUnit(entry, `${context}.units[${String(index)}]`),
    ),
  };
}

function parseCauseUnit(entry: unknown, context: string): CauseUnit {
  if (!isRecord(entry)) {
    throw new TypeError(`${context} must be { unit, folders, files, count }`);
  }
  return {
    unit: requiredString(entry['unit'], `${context}.unit`),
    folders: causePaths(entry['folders'], `${context}.folders`),
    files: causePaths(entry['files'], `${context}.files`),
    count: positiveInteger(entry['count'], `${context}.count`),
  };
}

function causePaths(value: unknown, context: string): string[] {
  if (!Array.isArray(value)) {
    throw new TypeError(`${context} must be an array of paths`);
  }
  return value.map((file: unknown, index: number) =>
    normalizeGitPath(requiredString(file, `${context}[${String(index)}]`)),
  );
}
