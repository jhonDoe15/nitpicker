import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../../shared/test-support/temp-projects.mts';
import { pmdMoments } from './pmd-moments.mts';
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
    const post = "nitpicker:runsAt('post-construct')";
    const request = "nitpicker:runsAt('request', 'construction')";
    const rule = (xpath: string): string =>
      `${HEAD}<rule name="Asks"><properties><property name="xpath"><value><![CDATA[\n${xpath}\n]]></value></property></properties></rule></ruleset>`;
    const root = projectWith({
      'facts.xml': rule(`//MethodCall[${post}] | //FieldAccess[${request}]`),
    });
    const [copy] = pmdSafeRulesets([path.join(root, 'facts.xml')], root);
    expect(readFileSync(copy ?? '', 'utf8')).toBe(
      rule(`//MethodCall[${pmdMoments(post)}] | //FieldAccess[${pmdMoments(request)}]`),
    );
  });

  it('reads a field written only at set-up as written in a constructor or injected, and only at start-up as neither', () => {
    const initial = 'VariableDeclarator/*[2]';
    const injected = (text: string) => text.includes('@Autowired') || text.includes('Inject');
    const setup = pmdMoments("nitpicker:writtenOnlyAt('setup')");
    const construction = pmdMoments("nitpicker:writtenOnlyAt('construction')");
    const startup = pmdMoments("nitpicker:writtenOnlyAt('startup')");

    expect([setup, construction, startup].map((text) => text.includes(initial))).toEqual([
      true,
      true,
      false,
    ]);
    expect([setup, construction, startup].map(injected)).toEqual([true, false, false]);
  });

  it('reads the call kind as unknown, so a rule keeps its own answer', () => {
    expect(pmdMoments('nitpicker:callKind()')).toBe("''");
  });

  it('answers a call it does not know, or names no moment, with a test that never holds', () => {
    expect(pmdMoments("nitpicker:other('startup')")).toBe(
      pmdMoments("nitpicker:runsAt('nowhere')"),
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
