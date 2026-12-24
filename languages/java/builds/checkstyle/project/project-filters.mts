import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { parseXml, type XmlElement } from '../../../../../shared/ingest/report-records.mts';
import type { CheckstyleRow } from '../checkstyle-xml.mts';
import { simpleName } from '../../../adapters/tool-config/checkstyle/checkstyle-layers.mts';
import { propertyOf } from './config-modules.mts';
import { javaPattern } from './java-pattern.mts';

export type RowTest = (row: CheckstyleRow) => boolean;
type Values = Readonly<Record<string, string | undefined>>;
type LineRange = { readonly from: number; readonly to: number };

const CONFIG_FOLDER = `\${config_loc}`;
const PATTERNS = ['files', 'checks', 'message'] as const;
const SUPPRESS_VALUES: ReadonlySet<string> = new Set([...PATTERNS, 'id', 'lines']);
const LINES = /^\s*\d+(?:-\d+)?(?:\s*,\s*\d+(?:-\d+)?)*\s*$/u;

function lineRanges(lines: string): LineRange[] {
  return lines.split(',').map((range) => {
    const [from = '', to = from] = range.split('-');
    return { from: Number(from), to: Number(to) };
  });
}

function suppression(values: Values): RowTest | undefined {
  const given = Object.entries(values).filter(([, value]) => value !== undefined);
  const { files, checks, message, id, lines } = values;
  const patterns = PATTERNS.map((name) => javaPattern(values[name] ?? ''));
  const [inFiles, ofChecks, withMessage] = patterns;
  if (
    given.some(([name]) => !SUPPRESS_VALUES.has(name)) ||
    [checks, message, id].every((value) => value === undefined) ||
    inFiles === undefined ||
    ofChecks === undefined ||
    withMessage === undefined ||
    (lines !== undefined && !LINES.test(lines))
  ) {
    return undefined;
  }
  const ranges = lines === undefined ? undefined : lineRanges(lines);
  return (row) => {
    const [check = '', module] = row.source.split('#');
    return (
      (files === undefined || inFiles.test(row.file)) &&
      (checks === undefined || ofChecks.test(check)) &&
      (message === undefined || withMessage.test(row.message)) &&
      (id === undefined || id === module) &&
      (ranges === undefined || ranges.some(({ from, to }) => row.line >= from && row.line <= to))
    );
  };
}

function anyOf(tests: readonly (RowTest | undefined)[]): RowTest | undefined {
  const known = tests.filter((test) => test !== undefined);
  return known.length === tests.length ? (row) => known.some((test) => test(row)) : undefined;
}

function suppressionFile(module: XmlElement, configFolder: string): RowTest | undefined {
  const file = (propertyOf(module, 'file') ?? '').replaceAll(CONFIG_FOLDER, configFolder);
  if (file.includes(`\${`) || !path.isAbsolute(file)) {
    return undefined;
  }
  if (!existsSync(file)) {
    return propertyOf(module, 'optional') === 'true' ? anyOf([]) : undefined;
  }
  return anyOf(
    parseXml(readFileSync(file, 'utf8')).children.map(({ name, attrs }) =>
      name === 'suppress' ? suppression(attrs) : undefined,
    ),
  );
}

function propertiesOf(module: XmlElement): Values {
  return Object.fromEntries(
    module.children.map(({ attrs }) => [attrs['name'] ?? '', attrs['value']]),
  );
}

function excludedFiles(module: XmlElement): RowTest | undefined {
  const pattern = javaPattern(propertyOf(module, 'fileNamePattern') ?? '');
  return pattern === undefined ? undefined : ({ file }) => pattern.test(file);
}

function rowsFilteredBy(module: XmlElement, configFolder: string): RowTest | undefined {
  switch (simpleName(module)) {
    case 'SuppressionFilter':
      return suppressionFile(module, configFolder);
    case 'SuppressionSingleFilter':
      return suppression(propertiesOf(module));
    case 'BeforeExecutionExclusionFileFilter':
      return excludedFiles(module);
    default:
      return undefined;
  }
}

export function filteredByAny(
  modules: readonly XmlElement[],
  configFolder: string,
): RowTest | undefined {
  return anyOf(modules.map((module) => rowsFilteredBy(module, configFolder)));
}
