import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../../../shared/test-support/temp-projects.mts';
import { HEAD, loadChecking, queryRule } from '../../../../test-support/pmd-engine-setup.mts';
import { loadFailure } from '../pmd-load-check.mts';
import { propertyTable } from './property-table.mts';
import { surelyLoads } from './surely-loads.mts';

const { version } = propertyTable();
const JARS = [`/repo/pmd-core-${version}.jar`, `/repo/pmd-java-${version}.jar`];
const NPATH = 'category/java/design.xml/NPathComplexity';
const projectWith = useTempProjects('nitpicker-pmd-sure-');

function rulesetOf(rules: string): string {
  return path.join(projectWith({ 'rules.xml': `${HEAD}${rules}</ruleset>` }), 'rules.xml');
}

function isSure(rules: string): boolean {
  return surelyLoads(JARS, [rulesetOf(rules)]);
}

function npath(changes: string, attributes = ''): string {
  return `<rule ref="${NPATH}"${attributes}>${changes}</rule>`;
}

function property(name: string, value: string): string {
  return npath(`<properties><property name="${name}" value="${value}"/></properties>`);
}

describe('rulesets PMD surely loads', () => {
  it.each([
    ['a description', '<description>Our rules</description>'],
    ['a whole category', '<rule ref="category/java/design.xml"/>'],
    ['the quick start rules', '<rule ref="rulesets/java/quickstart.xml"/>'],
    [
      'a category without a rule',
      '<rule ref="category/java/design.xml"><exclude name="A"/></rule>',
    ],
    [
      'a category at one priority',
      '<rule ref="category/java/design.xml"><priority>1</priority></rule>',
    ],
    ['a rule', npath('')],
    ['a query of the project', queryRule('Own')],
    ['a brace PMD never quotes', `<description/>${npath('<example>{</example>')}`],
    [
      'a rule by its own name',
      npath('', ' name="NPathComplexity" language="java" message="Too many paths"'),
    ],
    ['a rule with its texts and priority', npath('<description/><example/><priority>5</priority>')],
    ['a property', property('reportLevel', '100')],
    [
      'a property with a value element',
      npath('<properties><property name="reportLevel"><value>9</value></property></properties>'),
    ],
    ['a property of every rule', property('violationSuppressRegex', '.*generated.*')],
    [
      'file patterns',
      '<exclude-pattern>.*/gen/.*</exclude-pattern><include-pattern>a</include-pattern>',
    ],
  ])('include %s', (_, rules) => {
    expect(isSure(rules)).toBe(true);
  });

  it.each([
    ['a rule the project codes', '<rule name="Own" language="java" class="demo.Own"/>'],
    ['an unknown category', '<rule ref="category/java/none.xml"/>'],
    ['an unknown rule', '<rule ref="category/java/design.xml/None"/>'],
    ['a rule of another category', '<rule ref="category/java/errorprone.xml/NPathComplexity"/>'],
    ['a relative file', '<rule ref="other.xml"/>'],
    ['a new name', npath('', ' name="Paths"')],
    ['a deprecated reference', npath('', ' deprecated="true"')],
    ['a priority PMD has not', npath('<priority>9</priority>')],
    ['a priority with a space', npath('<priority> 1</priority>')],
    [
      'a whole category at a wrong priority',
      '<rule ref="category/java/design.xml"><priority/></rule>',
    ],
    ['an exclusion without a name', '<rule ref="category/java/design.xml"><exclude/></rule>'],
    ['an exclusion from one rule', npath('<exclude name="A"/>')],
    ['a property the rule has not', property('minimum', '1')],
    ['a property without a name', npath('<properties><property value="1"/></properties>')],
    ['a value PMD refuses', property('reportLevel', '0')],
    [
      'a property without a value',
      npath('<properties><property name="reportLevel"/></properties>'),
    ],
    [
      'a property of another type',
      npath('<properties><x name="reportLevel" value="1"/></properties>'),
    ],
    [
      'a property that defines itself',
      npath('<properties><property name="reportLevel" type="Integer" value="1"/></properties>'),
    ],
    [
      'two values for a property',
      npath(
        '<properties><property name="reportLevel" value="1"><value>2</value></property></properties>',
      ),
    ],
    [
      'an unknown element in a rule',
      '<rule ref="category/java/codestyle.xml/ControlStatementBraces"><x/></rule>',
    ],
    ['a wrong pattern', '<exclude-pattern>(</exclude-pattern>'],
    ['an unknown element', '<rules/>'],
    ['a brace PMD can quote in a warning', npath('<example>{</example>')],
    ['XML that is not well formed', '<rule>'],
  ])('leave %s to PMD', (_, rules) => {
    expect(isSure(rules)).toBe(false);
  });

  it('never include a query that a reference replaces, which PMD compiles', () => {
    const rule = 'category/java/bestpractices.xml/AvoidUsingHardCodedIP';
    const query = 'category/java/errorprone.xml/AvoidFieldNameMatchingTypeName';
    const change = '<properties><property name="xpath" value="//A"/></properties>';

    expect(isSure(`<rule ref="${rule}">${change}</rule>`)).toBe(false);
    expect(isSure(`<rule ref="${query}">${change}</rule>`)).toBe(false);
  });
});

describe('files PMD may not read', () => {
  it.each([
    ['with a byte order mark', Buffer.from(`\uFEFF${HEAD}</ruleset>`)],
    [
      'in another encoding',
      Buffer.from(`${HEAD}<description>\u00E9</description></ruleset>`, 'latin1'),
    ],
    ['with another root element', Buffer.from('<rules/>')],
  ])('are left to PMD %s', (_, bytes) => {
    const file = rulesetOf('');
    writeFileSync(file, bytes);

    expect(surelyLoads(JARS, [file])).toBe(false);
  });

  it('are left to PMD when they refer to another file or a comma splits their path', () => {
    const file = rulesetOf(npath(''));
    const split = path.join(projectWith({ 'a,b.xml': `${HEAD}</ruleset>` }), 'a,b.xml');

    expect(surelyLoads(JARS, [file])).toBe(true);
    expect(isSure(`<rule ref="${file}"/>`)).toBe(false);
    expect(surelyLoads(JARS, [file, split])).toBe(false);
  });
});

describe('the PMD load check', () => {
  it('starts no PMD for rulesets that surely load', () => {
    const { check, calls } = loadChecking({ status: 1, stderr: '' });
    const plan = { reportDir: projectWith({}), javaHome: '/jdk', pmdClasspath: JARS };

    expect(loadFailure(plan, [rulesetOf(npath(''))], check)).toBeUndefined();
    expect(calls).toHaveLength(0);
  });

  it('asks a PMD of another version', () => {
    const { check, calls } = loadChecking({ status: 0, stderr: '' });
    const pmdClasspath = ['/repo/pmd-core-7.0.0.jar', '/repo/pmd-java-7.0.0.jar'];
    const plan = { reportDir: projectWith({}), javaHome: '/jdk', pmdClasspath };

    expect(loadFailure(plan, [rulesetOf(npath(''))], check)).toBeUndefined();
    expect(calls).toHaveLength(1);
  });
});
