import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { parseXml } from '../../../../../shared/ingest/report-records.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';
import { addedModule, seesLineEnds, type AddedModule } from './added-modules.mts';

function property(name: string, value: string): string {
  return `<property name="${name}" value="${value}"/>`;
}

function read(name: string, children = ''): AddedModule | undefined {
  return addedModule(parseXml(`<module name="${name}">${children}</module>`));
}

describe('addedModule', () => {
  it('reads a module with its id, properties and messages, and drops its severity', () => {
    const children = [
      property('id', 'noPrint'),
      property('severity', 'warning'),
      property('format', 'System[.]out'),
      '<message key="illegal.regexp" value="Use a log, not \'{0}\'"/>',
    ].join('');
    expect(read('com.puppycrawl.tools.checkstyle.checks.regexp.RegexpCheck', children)).toEqual({
      name: 'Regexp',
      id: 'noPrint',
      properties: { format: 'System[.]out' },
      messages: { 'illegal.regexp': "Use a log, not '{0}'" },
    });
  });

  it.each([
    ['a module the engine lacks', 'Mine', ''],
    ['a class of the project', 'org.demo.RegexpCheck', ''],
    ['a property the module has not', 'EmptyStatement', property('format', 'a')],
    ['a severity that reports nothing', 'EmptyStatement', property('severity', 'ignore')],
    ['a property given twice', 'Regexp', property('format', 'a') + property('format', 'b')],
    ['a child that is no property or message', 'EmptyStatement', '<metadata name="a" value="b"/>'],
    ['a message with a formatted place', 'Regexp', '<message key="a" value="{0,number}"/>'],
    ['a value filled in elsewhere', 'Regexp', property('message', '${text}')],
    ['a pattern filled in elsewhere', 'Regexp', property('format', '${text}')],
    ['a pattern that never gives back', 'Regexp', property('format', 'a*+')],
    ['a pattern with a line break', 'Regexp', property('format', 'a\n  b')],
    ['a message with a line break', 'Regexp', '<message key="a" value="a\n  b"/>'],
    ['a switch that is neither on nor off', 'Regexp', property('illegalPattern', 'yes')],
    ['a token the module does not take', 'JavadocType', property('tokens', 'METHOD_DEF')],
    ['an annotation that is no name', 'JavadocType', property('allowedAnnotations', '@A')],
  ])('does not read %s', (_label, name, children) => {
    expect(read(name, children)).toBeUndefined();
  });

  it.each([
    ['JavadocStyle', 'scope', 'protected'],
    ['JavadocStyle', 'tokens', 'CLASS_DEF, METHOD_DEF'],
    ['JavadocType', 'allowedAnnotations', 'Generated, a.B'],
    ['RedundantModifier', 'jdkVersion', '1.8'],
    ['Regexp', 'format', '(?i-m)^\\*+(?!a)(?&lt;!b)(?:c)'],
    ['Regexp', 'errorLimit', '-1'],
  ])('reads %s with %s', (name, given, value) => {
    const written = value.replace('&lt;', '<');
    expect(read(name, property(given, value))?.properties).toEqual({ [given]: written });
  });
});

describe('the list of values the engine reads', () => {
  const file = new URL(
    '../../../../../engine/tests/rules/checkstyle-modules-readable.json',
    import.meta.url,
  );
  const cases = listOf(parseJson(readFileSync(file, 'utf8'))).map((entry) => ({
    name: textOf(fieldOf(entry, 'module')),
    given: textOf(fieldOf(entry, 'property')),
    value: textOf(fieldOf(entry, 'value')),
    isReadable: fieldOf(entry, 'isReadable') === true,
  }));

  it.each(cases)('agrees on $name with $given $value', ({ name, given, value, isReadable }) => {
    const child = { name: 'property', attrs: { name: given, value }, children: [] };
    const module = { name: 'module', attrs: { name }, children: [child] };
    expect(addedModule(module) !== undefined).toBe(isReadable);
  });
});

describe('seesLineEnds', () => {
  it.each([
    ['^a.*b$', false],
    ['a\\s+b', true],
    ['[^a]', true],
    ['(?s).', true],
    ['(?i)a', false],
    ['a*', true],
    ['[\\t-~]b', true],
    ['(?i)a++', true],
  ])('of a Regexp for %s is %s', (format, expected) => {
    expect(seesLineEnds({ name: 'Regexp', properties: { format }, messages: {} })).toBe(expected);
  });

  it('of a Regexp without a pattern is true, as an empty line is what it looks for', () => {
    expect(seesLineEnds({ name: 'Regexp', properties: {}, messages: {} })).toBe(true);
  });

  it('is false for a module that reads tokens or lines', () => {
    expect(seesLineEnds({ name: 'JavadocType', properties: {}, messages: {} })).toBe(false);
  });
});
