import { STREAMED_ROWS_COLLECTED } from '../../../catalog/rules/ids/data-rule-ids.mts';
import { RULES_TOOL } from '../../../catalog/rules/rules-tool.mts';
import type { RuleHint } from '../hint-types.mts';

export const STREAM_HINTS: readonly RuleHint[] = [
  {
    tool: RULES_TOOL,
    rules: [STREAMED_ROWS_COLLECTED],
    describe: (subject) =>
      `\`${subject}\` holds every row of a streamed query or server-side cursor at once, which is what streaming avoids and what runs out of memory on a large table`,
    allowed:
      'Work through a fixed-size batch inside the loop: append, and when `len(batch) >= 500` hand the batch on and `batch.clear()`; hand on the rest once after the loop. An exception fits only for a query that always returns few rows.',
  },
];
