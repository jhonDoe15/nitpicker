import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { zipOf } from '../../../../../shared/test-support/archives/zip-writer.mts';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';
import { resolvedRulesets, rulesetReader } from './pmd-catalog.mts';
import { onlyFiles, renderedRuleset, sarifOf } from './pmd-render.mts';
import {
  appliesAtPmdVersion,
  engineRule,
  overriddenProperties,
  portablePattern,
  projectRuleOnPmd,
  ruleLevel,
  runsOnEngine,
  runsOnPmd,
} from './pmd-rule-parts.mts';
import { TUNED_RULES } from './ported/pmd-tuned-rules.mts';

const XPATH = 'net.sourceforge.pmd.lang.rule.xpath.XPathRule';
const PORTED = 'net.sourceforge.pmd.lang.java.rule.bestpractices.MissingOverrideRule';
const TUNED = 'net.sourceforge.pmd.lang.java.rule.design.NPathComplexityRule';
const HEAD = '<ruleset name="demo" xmlns="http://pmd.sourceforge.net/ruleset/2.0.0">';

function query(name: string, xpath: string, extra = ''): string {
  return [
    `<rule name="${name}" language="java" class="${XPATH}" message="${name} found" ${extra}>`,
    '<priority>3</priority><properties>',
    `<property name="xpath"><value><![CDATA[${xpath}]]></value></property>`,
    '<property name="limit" type="Integer" value="3"/>',
    '</properties></rule>',
  ].join('');
}

const FILES: Readonly<Record<string, string>> = {
  'category/java/demo.xml': [
    HEAD,
    query('Shipped', '//A'),
    query('Old', '//B', 'deprecated="true"'),
    query('Ancient', '//C', 'maximumLanguageVersion="1.4"'),
    '<rule name="Coded" language="java" class="demo.CodedRule" message="coded"><priority>1</priority></rule>',
    '<rule name="Renamed" ref="Shipped" deprecated="true"/>',
    '</ruleset>',
  ].join(''),
  '/rules/own.xml': [
    HEAD,
    '<rule ref="category/java/demo.xml"><exclude name="Shipped"/></rule>',
    '<rule ref="category/java/demo.xml/Shipped" message="shipped, reworded">',
    '<priority>2</priority><properties><property name="limit" value="7"/></properties></rule>',
    query('Own', '//D'),
    '</ruleset>',
  ].join(''),
  '/rules/main.xml': [
    HEAD,
    String.raw`<exclude-pattern>\Q/project/src/test/\E.*</exclude-pattern>`,
    '<rule ref="/rules/own.xml"><exclude name="Own"/></rule>',
    '<rule ref="/rules/own.xml/Own"><properties><property name="limit"><value>9</value></property></properties></rule>',
    '</ruleset>',
  ].join(''),
  'category/java/ported.xml': `${HEAD}<rule name="Ported" language="java" class="${PORTED}" message="ported {0}"/></ruleset>`,
  '/rules/ported.xml': `${HEAD}<rule ref="category/java/ported.xml"/><rule ref="category/java/demo.xml/Coded"/></ruleset>`,
  '/rules/odd.xml': [
    HEAD,
    `<rule name="Blank" language="java" class="${XPATH}" message="blank"/>`,
    '<rule name="Classless" language="java" message="classless"/>',
    '</ruleset>',
  ].join(''),
  '/rules/renaming.xml': `${HEAD}<rule ref="/rules/own.xml/Own" name="Mine"/></ruleset>`,
};

function resolved(file: string): ReturnType<ReturnType<typeof resolvedRulesets>> {
  return resolvedRulesets((reference) => {
    const text = FILES[reference];
    if (text === undefined) {
      throw new Error(`no ${reference}`);
    }
    return text;
  })(file);
}

describe('resolvedRulesets', () => {
  it('follows whole-ruleset and single-rule references and leaves deprecated rules out', () => {
    const { rules } = resolved('/rules/own.xml');

    expect(rules.map(({ name, source }) => [name, source])).toEqual([
      ['Ancient', 'category/java/demo.xml'],
      ['Coded', 'category/java/demo.xml'],
      ['Shipped', 'category/java/demo.xml'],
      ['Own', '/rules/own.xml'],
    ]);
  });

  it('keeps every override on the way from the definition to the ruleset that runs', () => {
    const main = resolved('/rules/main.xml');
    const shipped = main.rules.find(({ name }) => name === 'Shipped');
    const own = main.rules.find(({ name }) => name === 'Own');

    expect(main.exclude).toEqual([String.raw`\Q/project/src/test/\E.*`]);
    expect(shipped?.overrides).toHaveLength(1);
    expect(own?.overrides).toHaveLength(1);
  });

  it('refuses a reference it cannot follow', () => {
    expect(() => resolved('/rules/renaming.xml')).toThrow('cannot follow');
    expect(() => resolved('/rules/missing.xml')).toThrow('no /rules/missing.xml');
    expect(() =>
      resolvedRulesets((reference) => {
        if (reference === 'bad.xml') {
          return '<ruleset><rule ref="oops"/></ruleset>';
        }
        throw new Error(`no ruleset "${reference}"`);
      })('bad.xml'),
    ).toThrow('no ruleset ""');
  });
});

describe('engine rules', () => {
  const main = resolved('/rules/main.xml');
  const named = (wanted: string) => {
    const rule = main.rules.find(({ name }) => name === wanted);
    if (rule === undefined) {
      throw new Error(`no ${wanted}`);
    }
    return rule;
  };

  it('sends XPath rules of the current language level to the engine', () => {
    expect(main.rules.filter(runsOnEngine).map(({ name }) => name)).toEqual(['Shipped', 'Own']);
  });

  it('leaves out of PMD a rule capped below the Java version PMD reads by default', () => {
    expect(main.rules.filter(runsOnPmd).map(({ name }) => name)).toEqual(['Coded']);
  });

  it('sends a rule written in Java to its port on the engine by its PMD class', () => {
    const ported = resolved('/rules/ported.xml');
    expect(ported.rules.filter(runsOnEngine).map((rule) => engineRule(rule, ported))).toEqual([
      {
        name: 'Ported',
        xpath: '',
        port: PORTED,
        message: 'ported {0}',
        exclude: [],
        include: [],
        properties: {},
        suppress: '',
        vouch: false,
      },
    ]);
    expect(engineRule(named('Shipped'), main).port).toBe('');
  });

  it('writes a rule with the outermost message, level and property values', () => {
    expect(engineRule(named('Shipped'), main)).toEqual({
      name: 'Shipped',
      xpath: '//A',
      port: '',
      message: 'shipped, reworded',
      suppress: '',
      properties: { limit: { type: 'Integer', value: '7' } },
      include: [],
      exclude: [String.raw`/project/src/test/.*`],
      vouch: false,
    });
    expect(engineRule(named('Own'), main).properties).toEqual({
      limit: { type: 'Integer', value: '9' },
    });
    expect(ruleLevel(named('Shipped'))).toBe('error');
    expect(ruleLevel(named('Own'))).toBe('warning');
    expect(ruleLevel(named('Coded'))).toBe('error');
  });

  it('turns a quoted section of a Java pattern into escaped text', () => {
    expect(portablePattern(String.raw`\Q/a.b/(c)\E.*`)).toBe(String.raw`/a\.b/\(c\).*`);
    expect(portablePattern('.*')).toBe('.*');
  });
});

describe('renderedRuleset', () => {
  it('refers to each rule where it is defined and repeats what the rulesets changed', () => {
    const main = resolved('/rules/main.xml');
    const text = renderedRuleset(
      main.name,
      main,
      main.rules.filter((rule) => !runsOnEngine(rule)),
    );

    expect(text).toBe(
      [
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<ruleset name="demo" xmlns="http://pmd.sourceforge.net/ruleset/2.0.0">',
        '  <description>demo</description>',
        String.raw`  <exclude-pattern>\Q/project/src/test/\E.*</exclude-pattern>`,
        '  <rule ref="category/java/demo.xml/Ancient"/>',
        '  <rule ref="category/java/demo.xml/Coded"/>',
        '</ruleset>',
        '',
      ].join('\n'),
    );
  });

  it('repeats a message, a priority and properties a reference set', () => {
    const main = resolved('/rules/main.xml');
    const text = renderedRuleset(
      'again',
      onlyFiles(['/project/A.java']),
      main.rules.filter(runsOnEngine),
    );

    expect(text).toBe(
      [
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<ruleset name="again" xmlns="http://pmd.sourceforge.net/ruleset/2.0.0">',
        '  <description>again</description>',
        '  <exclude-pattern>.*</exclude-pattern>',
        String.raw`  <include-pattern>\Q/project/A.java\E</include-pattern>`,
        '  <rule ref="category/java/demo.xml/Shipped" message="shipped, reworded">',
        '    <priority>2</priority>',
        '    <properties>',
        '      <property name="limit" value="7"/>',
        '    </properties>',
        '  </rule>',
        '  <rule ref="/rules/own.xml/Own">',
        '    <properties>',
        '      <property name="limit">',
        '        <value>9</value>',
        '      </property>',
        '    </properties>',
        '  </rule>',
        '</ruleset>',
        '',
      ].join('\n'),
    );
  });
});

describe('rulesetReader', () => {
  const projectWith = useTempProjects('nitpicker-pmd-rulesets-');

  it('reads a ruleset file, a ruleset shipped in the PMD jar, and refuses one it cannot find', () => {
    const root = projectWith({ 'own.xml': HEAD });
    const jar = path.join(root, 'pmd-java.jar');
    writeFileSync(jar, zipOf({ 'category/java/demo.xml': FILES['category/java/demo.xml'] ?? '' }));
    const read = rulesetReader(jar);

    expect(read(path.join(root, 'own.xml'))).toBe(HEAD);
    expect(read('category/java/demo.xml')).toBe(FILES['category/java/demo.xml']);
    expect(() => read('category/java/missing.xml')).toThrow(`${jar} has no ruleset`);
    expect(() => read('elsewhere/rules.xml')).toThrow('cannot tell where the PMD ruleset');
  });
});

describe('rule placement', () => {
  it('keeps an XPath rule without a query and a rule without a class off the engine', () => {
    const odd = resolved('/rules/odd.xml');

    expect(odd.rules.filter(runsOnEngine)).toEqual([]);
    expect(odd.rules.map((rule) => engineRule(rule, odd).port)).toEqual(['', '']);
  });

  it('writes a finding of a rule without a level as a warning', () => {
    const row = { file: '/p/A.java', rule: 'Other', line: 2, column: 3, message: 'm' };
    const sarif: unknown = JSON.parse(sarifOf([row], new Map()));

    expect(sarif).toEqual({
      version: '2.1.0',
      runs: [
        {
          tool: { driver: { name: 'PMD', rules: [] } },
          results: [
            {
              ruleId: 'Other',
              message: { text: 'm' },
              level: 'warning',
              locations: [
                {
                  physicalLocation: {
                    artifactLocation: { uri: 'file:///p/A.java' },
                    region: { startLine: 2, startColumn: 3 },
                  },
                },
              ],
            },
          ],
        },
      ],
    });
  });
});

describe('appliesAtPmdVersion', () => {
  const versioned = (attributes: string) =>
    resolvedRulesets(() => `${HEAD}${query('Bounded', '//A', attributes)}</ruleset>`)(
      '/bounded.xml',
    ).rules;

  it.each([
    ['no bounds', '', true],
    ['a maximum of 1.4', 'maximumLanguageVersion="1.4"', false],
    ['a maximum of 24', 'maximumLanguageVersion="24"', false],
    ['a maximum of 25', 'maximumLanguageVersion="25"', true],
    ['a maximum of 25-preview', 'maximumLanguageVersion="25-preview"', true],
    ['a maximum of 26', 'maximumLanguageVersion="26"', true],
    ['a minimum of 1.5', 'minimumLanguageVersion="1.5"', true],
    ['a minimum of 25', 'minimumLanguageVersion="25"', true],
    ['a minimum of 25-preview', 'minimumLanguageVersion="25-preview"', false],
    ['a minimum of 26', 'minimumLanguageVersion="26"', false],
    ['a window around 25', 'minimumLanguageVersion="8" maximumLanguageVersion="26"', true],
  ])('says whether a rule with %s runs at the version PMD parses at', (_case, attributes, runs) => {
    const rules = versioned(attributes);

    expect(rules.map(appliesAtPmdVersion)).toEqual([runs]);
    expect(rules.map(runsOnEngine)).toEqual([runs]);
  });
});

const GATE_FILES: Readonly<Record<string, string>> = {
  'category/java/ported.xml': FILES['category/java/ported.xml'] ?? '',
  '/rules/gate.xml': [
    HEAD,
    query('Plain', '//A'),
    query('Typed', '//B').replace(
      '<property name="limit"',
      [
        '<property name="s" type="String" value="a"/>',
        '<property name="r" type="Regex" value="a+"/>',
        '<property name="b" type="Boolean" value="true"/>',
        '<property name="l" type="List[String]" value="a|b"/>',
        '<property name="limit"',
      ].join(''),
    ),
    query('Untyped', '//C').replace(
      '<property name="limit"',
      '<property name="version" value="2.0"/><property name="limit"',
    ),
    query('Weighted', '//D').replace('type="Integer" value="3"', 'type="Double" value="1.5"'),
    query('Formatted', '//E').replace('Formatted found', `Formatted \${var}`),
    query('Suppressed', '//F').replace(
      '<property name="limit"',
      '<property name="violationSuppressXPath"><value>//G</value></property><property name="limit"',
    ),
    '<rule name="Coded" language="java" class="demo.CodedRule" message="coded"/>',
    `<rule name="Unshipped" language="java" class="${PORTED}" message="unshipped {0}"/>`,
    '<rule ref="category/java/ported.xml/Ported" name="Ported"/>',
    '</ruleset>',
  ].join(''),
  '/rules/ported-overrides.xml': `${HEAD}<rule ref="category/java/ported.xml/Ported" message="reworded"/></ruleset>`,
  '/rules/ported-suppressed.xml': [
    HEAD,
    '<rule ref="category/java/ported.xml/Ported"><priority>2</priority><properties>',
    '<property name="violationSuppressXPath" value="//A"/></properties></rule></ruleset>',
  ].join(''),
  '/rules/ported-property.xml': [
    HEAD,
    '<rule ref="category/java/ported.xml/Ported"><properties>',
    '<property name="threshold" value="2"/></properties></rule></ruleset>',
  ].join(''),
  'category/java/tuned.xml': `${HEAD}<rule name="Tuned" language="java" class="${TUNED}" message="tuned {0}"/></ruleset>`,
  '/rules/tuned.xml': [
    HEAD,
    '<rule ref="category/java/tuned.xml/Tuned"><properties>',
    '<property name="reportLevel" value="2"/></properties></rule></ruleset>',
  ].join(''),
  '/rules/tuned-twice.xml': [
    HEAD,
    '<rule ref="category/java/tuned.xml/Tuned"><properties>',
    '<property name="reportLevel" value="1"/></properties><properties>',
    '<property name="reportLevel" value="9"><value>3</value></property>',
    '<property name="reportLevel" value="2"/></properties></rule></ruleset>',
  ].join(''),
  '/rules/tuned-message.xml': `${HEAD}<rule ref="category/java/tuned.xml/Tuned" message="reworded"/></ruleset>`,
};

function rulesOf(file: string): ReturnType<ReturnType<typeof resolvedRulesets>>['rules'] {
  return resolvedRulesets((reference) => GATE_FILES[reference] ?? '')(file).rules;
}

function gated(file: string, name: string): (string | undefined)[] {
  return rulesOf(file)
    .filter((candidate) => candidate.name === name)
    .map(projectRuleOnPmd);
}

describe('rules whose limits a project sets', () => {
  it.each([
    ['/rules/tuned.xml', '2'],
    ['/rules/tuned-twice.xml', '3'],
  ])('sends the engine the limit PMD reads from %s: %s', (file, value) => {
    const sent = rulesOf(file).map((rule) => engineRule(rule, { include: [], exclude: [] }, true));

    expect(sent.map(({ port, properties }) => [port, properties])).toEqual([
      [TUNED, { reportLevel: { type: '', value } }],
    ]);
  });

  it('names the rules the engine reads every property of', () => {
    const ports = [
      'metrics/limits',
      'tuned/set',
      'tuned/defaults',
      'usage/set',
      'usage/defaults',
      'conversions/set',
      'conversions/defaults',
    ].flatMap((name) => {
      const listed = new URL(`../../../../../engine/tests/rules/${name}.json`, import.meta.url);
      return listOf(parseJson(readFileSync(listed, 'utf8'))).map((rule) =>
        textOf(fieldOf(rule, 'port')),
      );
    });

    expect([...TUNED_RULES].toSorted()).toEqual([...new Set(ports)].toSorted());
  });
});

describe('projectRuleOnPmd', () => {
  it.each([
    ['/rules/gate.xml', 'Plain', undefined],
    ['/rules/gate.xml', 'Typed', undefined],
    ['/rules/gate.xml', 'Suppressed', undefined],
    ['/rules/gate.xml', 'Untyped', 'its property version has no type the engine is tested on'],
    ['/rules/gate.xml', 'Weighted', 'its property limit has no type the engine is tested on'],
    ['/rules/gate.xml', 'Formatted', `its message uses \${...}`],
    ['/rules/gate.xml', 'Coded', 'the engine does not run it'],
    ['/rules/gate.xml', 'Unshipped', 'its class does not come from a shipped category'],
    ['/rules/gate.xml', 'Ported', undefined],
    ['/rules/ported-overrides.xml', 'Ported', 'an override changes its message'],
    ['/rules/ported-property.xml', 'Ported', 'an override changes its properties'],
    ['/rules/tuned.xml', 'Tuned', undefined],
    ['/rules/tuned-message.xml', 'Tuned', 'an override changes its message'],
    ['/rules/ported-suppressed.xml', 'Ported', undefined],
  ])('keeps %s %s on PMD only for the reason it gives: %s', (file, name, reason) => {
    expect(gated(file, name)).toEqual([reason]);
  });

  it('writes a vouched rule with the flag the engine reads and an unvouched one without it', () => {
    const rules = resolved('/rules/main.xml').rules.filter(({ name }) => name === 'Own');
    const scope = { include: [], exclude: [] };
    const own = {
      name: 'Own',
      xpath: '//D',
      port: '',
      message: 'Own found',
      suppress: '',
      properties: { limit: { type: 'Integer', value: '9' } },
      include: [],
      exclude: [],
      vouch: false,
    };

    expect(rules.map((rule) => engineRule(rule, scope, true))).toEqual([{ ...own, vouch: true }]);
    expect(rules.map((rule) => engineRule(rule, scope))).toEqual([own]);
  });
});

describe('resolvedRulesets of sparse rulesets', () => {
  const sparse: Readonly<Record<string, string>> = {
    'base.xml': `<ruleset><exclude-pattern/>${query('Base', '//A')}</ruleset>`,
    'both.xml': '<ruleset><rule ref="base.xml"/><rule ref="base.xml/Base"/></ruleset>',
    'loop.xml': '<ruleset><rule ref="loop.xml"/></ruleset>',
    'bare.xml':
      `<ruleset><rule name="Bare" language="java" class="${XPATH}">` +
      '<properties><property/></properties></rule></ruleset>',
  };
  const reading = () => resolvedRulesets((reference) => sparse[reference] ?? '');

  it('reads a ruleset without a name or messages, once for every ruleset that refers to it', () => {
    const resolve = reading();
    const base = resolve('base.xml');
    const bare = resolve('bare.xml').rules.map((rule) => engineRule(rule, base));
    const overridden = resolve('bare.xml').rules.flatMap((rule) =>
      overriddenProperties({ ...rule, overrides: [rule.definition] }),
    );

    expect([base.name, base.exclude, resolve('both.xml').rules.length]).toEqual(['', [''], 1]);
    expect(bare).toEqual([
      {
        name: 'Bare',
        xpath: '',
        port: '',
        message: '',
        suppress: '',
        properties: { '': { type: '', value: '' } },
        include: [],
        exclude: [''],
        vouch: false,
      },
    ]);
    expect(overridden.map(({ name }) => name)).toEqual(['property']);
  });

  it('refuses a ruleset that refers to itself', () => {
    expect(() => reading()('loop.xml')).toThrow('the PMD ruleset loop.xml refers to itself');
  });
});
