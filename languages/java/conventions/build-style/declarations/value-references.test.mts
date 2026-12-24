import { describe, expect, it } from 'vitest';
import { parseXml } from '../../../../../shared/ingest/report-records.mts';
import { declaredInPom, pomProperties } from './maven-formatter-declarations.mts';
import { gradleValue, mavenValue } from './value-references.mts';

const NOTHING = { text: '', properties: undefined, catalog: undefined };
const CATALOG = '[libraries]\nx = "y"\n[versions]\n# pinned\ngoogle-format = "1.22.0"\nbare = 3\n';

describe('gradleValue', () => {
  it.each([
    ['a quoted literal', '"1.2.3"', NOTHING, '1.2.3'],
    [
      'a version catalog entry',
      'libs.versions.google.format.get()',
      { catalog: CATALOG },
      '1.22.0',
    ],
    ['a catalog entry that is not there', 'libs.versions.other', { catalog: CATALOG }, undefined],
    ['a catalog entry with no quoted value', 'libs.versions.bare', { catalog: CATALOG }, undefined],
    ['a catalog entry with no catalog', 'libs.versions.other', {}, undefined],
    ['a catalog with no versions table', 'libs.versions.x', { catalog: '[libraries]' }, undefined],
    ['a variable of the script', 'fmt', { text: 'val fmt = "1.0"' }, '1.0'],
    ['an interpolated property', '"${fmt}"', { properties: 'fmt=2.0\n' }, '2.0'],
    ['a name set nowhere', 'fmt', {}, undefined],
    ['an expression it cannot follow', 'version("x")', {}, undefined],
  ])('reads %s', (_case, argument, context, expected) => {
    expect(gradleValue(argument, { ...NOTHING, ...context })).toBe(expected);
  });
});

describe('Maven properties', () => {
  it('reads a property with no text as empty', () => {
    const properties = pomProperties([
      parseXml('<project><properties><a/></properties></project>'),
    ]);

    expect(mavenValue('v${a}', properties)).toBe('v');
  });

  it('declares no formatter for an artifact id with no text', () => {
    const file = { file: 'pom.xml', text: '<project><artifactId/></project>' };

    expect(declaredInPom(file, new Map())).toEqual({ entries: [], notes: [] });
  });
});
