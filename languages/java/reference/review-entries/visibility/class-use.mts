import {
  DUPLICATE_CLASS_RULE,
  TEST_ONLY_TOOL,
  UNREAD_PARAMETER_RULE,
  UNUSED_CLASS_RULE,
  UNUSED_METHOD_RULE,
} from '../../../catalog/rules/review-rule-names.mts';
import { ruleEntry } from '../../../../../shared/reference/entry.mts';
import type { RuleEntry } from '../../../../../shared/reference/typed/entry-types.mts';
import { JVM_ANALYZERS, JVM_BUILDS } from '../../catalog-rules.mts';

const SHARED = {
  page: 'java-nitpicker',
  analyzers: JVM_ANALYZERS,
  builds: JVM_BUILDS,
  tool: TEST_ONLY_TOOL,
  docs: [{ label: 'Java preset guide', path: 'docs/java-preset/review-rules.md' }],
};

function exceptionFor(rule: string): { readonly key: string; readonly rule: string } {
  return { key: 'exceptions', rule: `${TEST_ONLY_TOOL}/${rule}` };
}

export function classUseEntries(): RuleEntry[] {
  return [
    ruleEntry({
      ...SHARED,
      rule: UNUSED_CLASS_RULE,
      summary:
        'A top-level Java class of an application that no code, test or project file of the build names, or that only classes of one unused group name. A nested type of a used class counts too. Groups and nested types are report-only.',
      why: 'javac, Error Prone, PMD and SpotBugs read one module at a time and cannot know that nothing uses a class. Dead classes are still read, compiled, changed and tested by accident.',
      allowed: 'Delete the class.',
      exception: exceptionFor(UNUSED_CLASS_RULE),
    }),
    ruleEntry({
      ...SHARED,
      rule: UNUSED_METHOD_RULE,
      summary:
        'Report-only: a method of an application that no code of the whole build calls, or that only tests call.',
      why: 'javac, Error Prone, PMD and SpotBugs read one module at a time, so they only find unused private methods. A dead method is still read, changed and tested, and it keeps the code it calls alive.',
      allowed: 'Delete the method, with any test of it.',
      exception: exceptionFor(UNUSED_METHOD_RULE),
    }),
    ruleEntry({
      ...SHARED,
      rule: UNREAD_PARAMETER_RULE,
      summary:
        'Report-only: a parameter of an interface or overridden method that no implementation in the whole build reads.',
      why: 'An override must keep the parameters of the method it implements, so tools that read one method skip it, and the interface has no body to read. Every caller keeps working out a value that nothing uses.',
      allowed:
        'Remove the parameter from the topmost declaration, the implementations and the callers.',
      exception: exceptionFor(UNREAD_PARAMETER_RULE),
    }),
    ruleEntry({
      ...SHARED,
      rule: DUPLICATE_CLASS_RULE,
      summary: 'A class that two modules on the same runtime class path both declare.',
      why: 'The JVM loads the first copy and ignores the other without a message. Which one runs depends on the class path order, and a fix in the other copy has no effect.',
      allowed: 'Keep one copy and let the other module depend on it.',
      exception: exceptionFor(DUPLICATE_CLASS_RULE),
    }),
  ];
}
