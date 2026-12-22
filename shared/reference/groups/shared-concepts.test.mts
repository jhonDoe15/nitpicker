import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';
import { GROUPS } from './counterpart-groups.mts';

const RULES = 'languages/java/gradle/rulesets/pmd-main-ruleset';
const CONCEPT = /<property name="sharedConcept" type="String" value="(?<concept>[^"]*)"/u;

function javaConcept(rule: string): string | undefined {
  return CONCEPT.exec(readFileSync(`${RULES}/${rule}.xml`, 'utf8'))?.groups?.['concept'];
}

it('marks as shared the groups whose Java rule names the same concept', () => {
  const shared = GROUPS.filter((group) => group.sharedConcept !== undefined).map((group) => ({
    java: group.java,
    typescript: group.typescript,
    named: javaConcept(group.java ?? ''),
    marked: group.sharedConcept,
  }));

  expect(shared).toEqual([
    {
      java: 'NewlineOnlyLineSplit',
      typescript: 'nitpicker/no-newline-only-line-split',
      named: 'newline-only-split',
      marked: 'newline-only-split',
    },
    {
      java: 'HostPortColonSplit',
      typescript: 'nitpicker/no-host-port-colon-split',
      named: 'host-port-split',
      marked: 'host-port-split',
    },
  ]);
});
