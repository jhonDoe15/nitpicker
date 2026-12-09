import { JOB_ITEM_FAILURE_STOPS_RUN } from '../../../catalog/rules/ids/runtime-rule-ids.mts';
import { RULES_TOOL } from '../../../catalog/rules/rules-tool.mts';
import { parseEffect } from '../effects/subject.mts';
import type { RuleHint } from '../hint-types.mts';

function describe(subject: string): string {
  const { path, fields } = parseEffect(subject);
  const [call = '<call>', job = 'job'] = fields;
  return `\`${path[0] ?? '<function>'}\` is a ${job} whose loop calls \`${call}\` for each item with no \`try\` around the work of one item: the first item that raises stops every item after it until the next run, and an item that keeps failing blocks the rest for good`;
}

export const JOB_HINTS: readonly RuleHint[] = [
  {
    tool: RULES_TOOL,
    rules: [JOB_ITEM_FAILURE_STOPS_RUN],
    describe,
    allowed:
      'Wrap the work for one item in `try`/`except` that records the failure and goes on, enqueue one task per item (`task.delay(item)`) so the queue isolates them, or collect the results and report the failures after the loop. A job that must fail the whole run on purpose belongs in an exception with that reason.',
  },
];
