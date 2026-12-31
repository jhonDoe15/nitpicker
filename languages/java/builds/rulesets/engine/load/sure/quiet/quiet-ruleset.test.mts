import { describe, expect, it } from 'vitest';
import { strictXml } from '../strict-xml.mts';
import { isQuiet } from './quiet-ruleset.mts';

const DESIGN = 'category/java/design.xml';
const QUICK_START = 'rulesets/java/quickstart.xml';
const RULES = new Set([`${DESIGN}/GodClass`, `${DESIGN}/NPathComplexity`]);
const GOD_CLASS = reference(`${DESIGN}/GodClass`);
const OWN = '<rule name="Own"/>';

function reference(ref: string, inside = ''): string {
  return `<rule ref="${ref}">${inside}</rule>`;
}

function properties(...names: string[]): string {
  const written = names.map((name) => `<property name="${name}" value="1"/>`);
  return `<properties>${written.join('')}</properties>`;
}

function isQuietWith(rules: string, name = 'name="demo"', description = '<description/>'): boolean {
  const root = strictXml(`<ruleset ${name}>${description}${rules}</ruleset>`);
  return root !== undefined && isQuiet(root, RULES);
}

describe('rulesets PMD surely has nothing to warn about', () => {
  it.each([
    ['no rules', ''],
    ['rules that differ', GOD_CLASS + reference(`${DESIGN}/NPathComplexity`) + OWN],
    ['the quick start rules', reference(QUICK_START) + OWN],
    ['an exclusion', reference(DESIGN, '<exclude name="GodClass"/>')],
    ['properties that differ', reference(`${DESIGN}/GodClass`, properties('a', 'b'))],
  ])('include one with %s', (_, rules) => {
    expect(isQuietWith(rules)).toBe(true);
  });

  it.each([
    ['a rule twice', GOD_CLASS + GOD_CLASS],
    ['a category twice', reference(DESIGN) + reference(DESIGN)],
    ['a rule beside its category', reference(DESIGN) + GOD_CLASS],
    ['a rule beside the quick start rules', reference(QUICK_START) + GOD_CLASS],
    ['two rules of the project with one name', OWN + OWN],
    ['a rule of the project named as one of PMD', `${GOD_CLASS}<rule name="GodClass"/>`],
    ['an exclusion of a rule that is not there', reference(DESIGN, '<exclude name="Own"/>')],
    ['a property twice', reference(`${DESIGN}/GodClass`, properties('a', 'a'))],
  ])('leave out one with %s', (_, rules) => {
    expect(isQuietWith(rules)).toBe(false);
  });

  it('leave out one without a name or a description', () => {
    expect(isQuietWith('', '')).toBe(false);
    expect(isQuietWith('', 'name=" "')).toBe(false);
    expect(isQuietWith('', undefined, '')).toBe(false);
  });
});
