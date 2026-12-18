import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { pmdSafeRulesets } from './pmd-safe.mts';

const HEAD = '<ruleset name="demo" xmlns="http://pmd.sourceforge.net/ruleset/2.0.0">';
const FACTS = `${HEAD}<rule name="Asks"><properties><property name="xpath"><value><![CDATA[
//FieldDeclaration[not(nitpicker:writtenOnlyAt('setup', 'shutdown') and nitpicker:injected())]
]]></value></property></properties></rule></ruleset>`;

describe('pmdSafeRulesets', () => {
  const projectWith = useTempProjects('nitpicker-pmd-safe-');

  it('reads every fact call as false() in a copy, and points the rulesets that use the rule to it', () => {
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
    expect(path.dirname(wrapper ?? '')).toBe(report);
    const text = readFileSync(wrapper ?? '', 'utf8');
    const facts = /ref="([^"]+facts\.xml)\/Asks"/u.exec(text)?.[1] ?? '';
    expect(path.dirname(facts)).toBe(report);
    expect(text).toContain(`ref="${plain}"`);
    expect(readFileSync(facts, 'utf8')).toContain('//FieldDeclaration[not(false() and false())]');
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
