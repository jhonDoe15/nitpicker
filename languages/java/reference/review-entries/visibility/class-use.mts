import { TEST_ONLY_TOOL, UNUSED_CLASS_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { ruleEntry } from '../../typed/entry-views.mts';
import type { RuleEntry } from '../../typed/entry-views.mts';
import { JVM_ANALYZERS, JVM_BUILDS } from '../../catalog-rules.mts';

const SHARED = {
  page: 'java-nitpicker',
  analyzers: JVM_ANALYZERS,
  builds: JVM_BUILDS,
  tool: TEST_ONLY_TOOL,
  docs: [{ label: 'Java preset guide', path: 'docs/java-preset/review-rules.md' }],
};

export function classUseEntries(): RuleEntry[] {
  return [
    ruleEntry({
      ...SHARED,
      rule: UNUSED_CLASS_RULE,
      summary:
        'A top-level Java class of an application that no code, test or project file of the build names.',
      why: 'javac, Error Prone, PMD and SpotBugs read one module at a time and cannot know that nothing uses a class. Dead classes are still read, compiled, changed and tested by accident.',
      allowed: 'Delete the class.',
      exception: { key: 'exceptions', rule: `${TEST_ONLY_TOOL}/${UNUSED_CLASS_RULE}` },
    }),
  ];
}
