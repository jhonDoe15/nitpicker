import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { childrenNamed, parseXml } from '../../../../../shared/ingest/report-records.mts';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { filteredByAny, type RowTest } from './project-filters.mts';

const projectWith = useTempProjects('nitpicker-project-filters-');
const ROW = {
  file: '/work/src/main/java/demo/Legacy.java',
  line: 12,
  column: 3,
  message: "Name 'X' must match pattern.",
  source: 'com.puppycrawl.tools.checkstyle.checks.naming.MethodNameCheck#names',
};
const LOCATION = `\${config_loc}/suppressions.xml`;

function filter(name: string, properties: Readonly<Record<string, string>>): string {
  const lines = Object.entries(properties).map(
    ([key, value]) => `<property name="${key}" value="${value}"/>`,
  );
  return `<module name="${name}">${lines.join('')}</module>`;
}

function filtered(modules: readonly string[], folder = '/work'): RowTest | undefined {
  const root = parseXml(`<module name="Checker">${modules.join('')}</module>`);
  return filteredByAny(childrenNamed(root, 'module'), folder);
}

function fromFile(entries: string): RowTest | undefined {
  const folder = projectWith({ 'suppressions.xml': `<suppressions>${entries}</suppressions>` });
  return filtered([filter('SuppressionFilter', { file: LOCATION })], folder);
}

describe('filteredByAny', () => {
  it('suppresses nothing without a filter', () => {
    expect(filtered([])?.(ROW)).toBe(false);
  });

  it.each([
    ['files and checks', 'files="Legacy\\.java" checks="MethodName"', true],
    ['the full check name', 'files="." checks="naming\\.MethodNameCheck$"', true],
    ['another check', 'files="Legacy" checks="TypeName"', false],
    ['another file', 'files="Modern" checks="."', false],
    ['the id', 'files="." id="names"', true],
    ['another id', 'files="." id="name"', false],
    ['the message', 'message="must match"', true],
    ['a line range', 'files="." checks="." lines="1-3, 10-12"', true],
    ['one line', 'files="." checks="." lines="12"', true],
    ['other lines', 'files="." checks="." lines="1,13-20"', false],
  ])('reads a suppress entry by %s', (_label, entry, expected) => {
    expect(fromFile(`<suppress ${entry}/>`)?.(ROW)).toBe(expected);
  });

  it('suppresses a row that any entry names', () => {
    const entries = '<suppress files="Modern" checks="."/><suppress files="Legacy" checks="."/>';
    expect(fromFile(entries)?.(ROW)).toBe(true);
  });

  it.each([
    ['columns', '<suppress files="." checks="." columns="3"/>'],
    ['an XPath entry', '<suppress-xpath files="." checks="." query="//METHOD_DEF"/>'],
    ['no check, id or message', '<suppress files="."/>'],
    ['a line list it cannot read', '<suppress files="." checks="." lines="a"/>'],
    ['a blank inside a line range', '<suppress files="." checks="." lines="9 - 12"/>'],
    ['a line break in a pattern', '<suppress files="." message="must\nmatch"/>'],
    ['Java-only pattern syntax', '<suppress files="[a-z&&[^b]]" checks="."/>'],
    ['an invalid pattern', '<suppress files="." checks="("/>'],
  ])('does not answer a file with %s', (_label, entries) => {
    expect(fromFile(entries)).toBeUndefined();
  });

  it('finds the suppression file in a folder with dollar signs in its name', () => {
    const entry = '<suppressions><suppress files="." checks="."/></suppressions>';
    const folder = path.join(projectWith({ '$$work$&/suppressions.xml': entry }), '$$work$&');
    expect(filtered([filter('SuppressionFilter', { file: LOCATION })], folder)?.(ROW)).toBe(true);
  });

  it('reads one suppression from the filter that holds it', () => {
    const single = filter('SuppressionSingleFilter', { files: 'Legacy', checks: 'MethodName' });
    expect(filtered([single])?.(ROW)).toBe(true);
  });

  it('leaves out the files a file filter excludes before the run', () => {
    const name = 'BeforeExecutionExclusionFileFilter';
    expect(filtered([filter(name, { fileNamePattern: 'Legacy\\.java$' })])?.(ROW)).toBe(true);
    expect(filtered([filter(name, {})])).toBeUndefined();
    expect(filtered([filter(name, { fileNamePattern: 'module\\-info' })])).toBeUndefined();
  });

  it('answers a missing suppression file only when it is optional', () => {
    const file = path.join(projectWith({}), 'missing.xml');
    expect(filtered([filter('SuppressionFilter', { file })])).toBeUndefined();
    expect(filtered([filter('SuppressionFilter', { file, optional: 'true' })])?.(ROW)).toBe(false);
  });

  it.each([`\${other}/suppressions.xml`, 'suppressions.xml', ''])(
    'does not answer the suppression file "%s", which it cannot place',
    (file) => {
      expect(filtered([filter('SuppressionFilter', { file })])).toBeUndefined();
    },
  );

  it('does not answer when any filter is one it does not know', () => {
    const known = filter('SuppressionSingleFilter', { checks: 'MethodName' });
    expect(filtered([known, filter('SuppressWarningsFilter', {})])).toBeUndefined();
  });
});
