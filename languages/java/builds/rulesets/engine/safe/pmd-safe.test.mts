import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../../shared/test-support/temp-projects.mts';
import { pmdSafeRulesets } from './pmd-safe.mts';

const HEAD = '<ruleset name="demo" xmlns="http://pmd.sourceforge.net/ruleset/2.0.0">';
const FACTS = `${HEAD}<rule name="Asks"><properties><property name="xpath"><value><![CDATA[
//FieldDeclaration[not(nitpicker:changedOnlyAt('setup', 'shutdown') and nitpicker:runsAt('health'))]
]]></value></property></properties></rule></ruleset>`;

describe('pmdSafeRulesets', () => {
  const projectWith = useTempProjects('nitpicker-pmd-safe-');

  it('reads an unsupported fact call as false() in a copy, and points the rulesets that use the rule to it', () => {
    const root = projectWith({
      'rules/facts.xml': FACTS,
      'rules/plain.xml': `${HEAD}<rule ref="category/java/bestpractices.xml/MissingOverride"/></ruleset>`,
      'wrapper.xml': `${HEAD}<rule ref="rules/facts.xml/Asks"/><rule ref="rules/plain.xml"/></ruleset>`,
      'report/.keep': '',
    });
    const report = path.join(root, 'report');
    const plain = path.join(root, 'rules/plain.xml');
    const [wrapper, kept] = pmdSafeRulesets([path.join(root, 'wrapper.xml'), plain], report);
    expect(kept).toBe(plain);
    const facts = path.join(report, 'pmd-safe-facts.xml');
    expect(wrapper).toBe(path.join(report, 'pmd-safe-wrapper.xml'));
    expect(readFileSync(wrapper ?? '', 'utf8')).toBe(
      `${HEAD}<rule ref="${facts}/Asks"/><rule ref="${plain}"/></ruleset>`,
    );
    expect(readFileSync(facts, 'utf8')).toBe(
      FACTS.replace(
        "nitpicker:changedOnlyAt('setup', 'shutdown') and nitpicker:runsAt('health')",
        'false() and false()',
      ),
    );
  });

  it('reads the set-up moments from the declaring method, constructor or initializer', () => {
    const root = projectWith({
      'facts.xml': `${HEAD}<rule name="Asks"><properties><property name="xpath"><value><![CDATA[
//MethodCall[nitpicker:runsAt('post-construct')] | //FieldAccess[nitpicker:runsAt('request', 'construction')]
]]></value></property></properties></rule></ruleset>`,
    });
    const [copy] = pmdSafeRulesets([path.join(root, 'facts.xml')], root);
    const unit = 'self::MethodDeclaration or self::ConstructorDeclaration or self::Initializer';
    const postConstruct =
      "self::MethodDeclaration[pmd-java:hasAnnotation('jakarta.annotation.PostConstruct') or " +
      "pmd-java:hasAnnotation('javax.annotation.PostConstruct') or " +
      "(@Name = 'afterPropertiesSet' and @Arity = 0)]";
    const construction = 'self::ConstructorDeclaration or self::Initializer[not(@Static = true())]';
    const around = `exists(ancestor-or-self::*[${unit}][1]`;
    const methodCall = `//MethodCall[${around}[${postConstruct}])]`;
    const fieldAccess = `//FieldAccess[${around}[${construction}])]`;
    expect(readFileSync(copy ?? '', 'utf8')).toBe(
      `${HEAD}<rule name="Asks"><properties><property name="xpath"><value><![CDATA[
${methodCall} | ${fieldAccess}
]]></value></property></properties></rule></ruleset>`,
    );
  });

  it('hands back a ruleset with no fact call, and a name it cannot find, as they are', () => {
    const root = projectWith({ 'plain.xml': `${HEAD}</ruleset>` });
    const plain = path.join(root, 'plain.xml');
    expect(pmdSafeRulesets([plain, 'category/java/design.xml'], root)).toEqual([
      plain,
      'category/java/design.xml',
    ]);
  });
});
