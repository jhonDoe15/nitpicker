import { NEEDLESS_PUBLIC_RULE, TEST_ONLY_TOOL } from '../../../catalog/rules/review-rule-names.mts';
import { ruleEntry } from '../../../../../shared/reference/entry.mts';
import type { RuleEntry } from '../../../../../shared/reference/typed/entry-types.mts';
import { JVM_ANALYZERS, JVM_BUILDS } from '../../catalog-rules.mts';

export function needlessPublicEntry(): RuleEntry {
  return ruleEntry({
    page: 'java-nitpicker',
    analyzers: JVM_ANALYZERS,
    builds: JVM_BUILDS,
    tool: TEST_ONLY_TOOL,
    rule: NEEDLESS_PUBLIC_RULE,
    summary:
      'Report-only: a public top-level Java type of an application that only its own package uses.',
    why: 'javac, Error Prone and PMD read one module at a time and cannot know who else uses a type. A public type that nobody outside needs widens what a reader has to consider.',
    allowed: 'Declare the type package-private.',
    exception: { note: 'It never fails a run, so it takes no exception.' },
    docs: [{ label: 'Java preset guide', path: 'docs/java-preset/review-rules.md' }],
  });
}
