import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { parseXml, type XmlElement } from '../../../../../shared/ingest/report-records.mts';
import { textOf } from '../../../../../shared/values/readers.mts';
import type { CheckstyleRow } from '../checkstyle-xml.mts';
import { simpleName } from '../../../adapters/tool-config/checkstyle/checkstyle-layers.mts';
import { propertyOf } from './config-modules.mts';
import { javaPattern } from './java-pattern.mts';

export type RowTest = (row: CheckstyleRow) => boolean;
type Values = Readonly<Record<string, string | undefined>>;
type LineRange = { readonly from: number; readonly to: number };

const CONFIG_FOLDER = `\${config_loc}`;
const NAMED_BY: ReadonlySet<string> = new Set(['checks', 'message', 'id']);
const LINES = /^\s*\d+(?:-\d+)?(?:\s*,\s*\d+(?:-\d+)?)*\s*$/u;

function lineRanges(lines: string): LineRange[] {
  return lines.split(',').map((range) => {
    const [from = '', to = from] = range.split('-');
    return { from: Number(from), to: Number(to) };
  });
}

function lineTest(lines: string): RowTest | undefined {
  if (!LINES.test(lines)) {
    return undefined;
  }
  const ranges = lineRanges(lines);
  return ({ line }) => ranges.some(({ from, to }) => line >= from && line <= to);
}

function patternTest(text: string, read: (row: CheckstyleRow) => string): RowTest | undefined {
  const pattern = javaPattern(text);
  return pattern === undefined ? undefined : (row) => pattern.test(read(row));
}

const VALUE_TESTS: Readonly<Record<string, (value: string) => RowTest | undefined>> = {
  files: (value) => patternTest(value, ({ file }) => file),
  checks: (value) => patternTest(value, ({ source }) => source.replace(/#.*$/su, '')),
  message: (value) => patternTest(value, ({ message }) => message),
  id: (value) => (row) => row.source.includes('#') && row.source.replace(/^[^#]*#/u, '') === value,
  lines: lineTest,
};

function suppression(values: Values): RowTest | undefined {
  const given = Object.entries(values);
  if (!given.some(([name]) => NAMED_BY.has(name))) {
    return undefined;
  }
  const tests = given.map(([name, value]) => VALUE_TESTS[name]?.(textOf(value)));
  const known = tests.filter((test) => test !== undefined);
  return known.length === tests.length ? (row) => known.every((test) => test(row)) : undefined;
}

function anyOf(tests: readonly (RowTest | undefined)[]): RowTest | undefined {
  const known = tests.filter((test) => test !== undefined);
  return known.length === tests.length ? (row) => known.some((test) => test(row)) : undefined;
}

function suppressionFile(module: XmlElement, configFolder: string): RowTest | undefined {
  const file = textOf(propertyOf(module, 'file')).replaceAll(CONFIG_FOLDER, () => configFolder);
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
    module.children.map(({ attrs }) => [textOf(attrs['name']), attrs['value']]),
  );
}

function excludedFiles(module: XmlElement): RowTest | undefined {
  const pattern = propertyOf(module, 'fileNamePattern');
  return pattern === undefined ? undefined : patternTest(pattern, ({ file }) => file);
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
