import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';
import { GROUPS } from './counterpart-groups.mts';

const RULES = 'languages/java/gradle/rulesets/pmd-main-ruleset';

it('marks as shared the rules whose Java side names the same concept', () => {
  const shared = GROUPS.filter((group) => group.sharedConcept !== undefined);

  expect(shared).toHaveLength(2);
  for (const { java, typescript, sharedConcept } of shared) {
    expect(typescript).toBeDefined();
    expect(readFileSync(`${RULES}/${java ?? ''}.xml`, 'utf8')).toContain(
      `<property name="sharedConcept" type="String" value="${sharedConcept ?? ''}"`,
    );
  }
});
