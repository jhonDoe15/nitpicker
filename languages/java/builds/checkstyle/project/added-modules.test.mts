import { describe, expect, it } from 'vitest';
import { parseXml } from '../../../../../shared/ingest/report-records.mts';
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
    ['a value filled in elsewhere', 'Regexp', property('message', '\${text}')],
    ['a pattern filled in elsewhere', 'Regexp', property('format', '\${text}')],
    ['a pattern with a named group', 'Regexp', property('format', '(?&lt;a&gt;b)')],
    ['a pattern with a back reference', 'Regexp', property('format', '(a)\\1')],
    ['a pattern with a possessive count', 'Regexp', property('format', 'a*+')],
    ['a pattern with an unknown flag', 'Regexp', property('format', '(?x)a')],
    ['a switch that is neither on nor off', 'Regexp', property('illegalPattern', 'yes')],
    ['a limit that is no number', 'Regexp', property('errorLimit', 'ten')],
    ['a scope it does not know', 'JavadocType', property('scope', 'all')],
    ['a token the module does not take', 'JavadocType', property('tokens', 'METHOD_DEF')],
    ['an annotation that is no name', 'JavadocType', property('allowedAnnotations', '@A')],
    ['a release that is no number', 'RedundantModifier', property('jdkVersion', 'latest')],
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

describe('seesLineEnds', () => {
  it.each([
    ['^a.*b$', false],
    ['a\\s+b', true],
    ['[^a]', true],
    ['(?s).', true],
    ['(?i)a', false],
  ])('of a Regexp for %s is %s', (format, expected) => {
    expect(seesLineEnds({ name: 'Regexp', properties: { format }, messages: {} })).toBe(expected);
  });

  it('is false for a module that reads tokens or lines', () => {
    expect(seesLineEnds({ name: 'JavadocType', properties: {}, messages: {} })).toBe(false);
  });
});
