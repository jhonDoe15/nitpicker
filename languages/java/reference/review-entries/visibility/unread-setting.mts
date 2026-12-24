import { STRUCTURE_TOOL, UNREAD_SETTING_RULE } from '../../../catalog/rules/index-rule-names.mts';
import { ruleEntry } from '../../typed/entry-views.mts';
import type { RuleEntry } from '../../typed/entry-views.mts';
import { JVM_ANALYZERS, JVM_BUILDS } from '../../catalog-rules.mts';

export function unreadSettingEntry(): RuleEntry {
  return ruleEntry({
    page: 'java-nitpicker',
    analyzers: JVM_ANALYZERS,
    builds: JVM_BUILDS,
    tool: STRUCTURE_TOOL,
    rule: UNREAD_SETTING_RULE,
    summary:
      'Report-only: a setting of a `@ConfigurationProperties` type that no code of the whole build reads.',
    why: 'Spring binds the setting by reflection, so its accessors look used to every other tool. Whoever sets it sees no effect and no error.',
    allowed: 'Use the setting where it was meant to apply, or delete it.',
    exception: { note: 'It never fails a run, so it takes no exception.' },
    docs: [{ label: 'Java preset guide', path: 'docs/java-preset/spring-configuration-files.md' }],
  });
}
