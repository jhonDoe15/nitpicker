import {
  IO_IN_LOOP,
  EARLY_WAIT_ON_STARTED_WORK,
} from '../../../catalog/rules/ids/data-rule-ids.mts';
import { RULES_TOOL } from '../../../catalog/rules/rules-tool.mts';
import { parseEffect, pathPhrase } from '../subject/subject.mts';
import type { RuleHint } from '../hint-types.mts';

const DATABASE_ADVICE =
  'Batch it: fetch or write all items in one query (`WHERE id IN (...)`, `in_bulk`, `bulk_create`, `bulk_update`, `executemany`, a join or `selectinload`). Running the calls concurrently still sends one query per item, whether in `asyncio.gather` or a task group.';
const REMOTE_ADVICE =
  'Batch it: use an endpoint that takes all items in one request, or send fixed-size chunks of the items (`itertools.batched`). When there is none, run the requests concurrently with a bound: an `asyncio.Semaphore` (or anyio and trio `CapacityLimiter`) inside the task, or a `ThreadPoolExecutor(max_workers=n)`. The `unbounded-fan-out` rule checks the bound of a concurrent fan-out.';

function describe(subject: string): string {
  const { path, fields } = parseEffect(subject);
  const [kind, mode] = fields;
  const effect = kind === 'database' ? 'a database query' : 'a remote request';
  const concurrent = mode === 'concurrent' ? ', started concurrently' : '';
  return `${pathPhrase(path)} sends ${effect} once per item of a loop${concurrent}`;
}

function allowed(subject: string): string {
  return parseEffect(subject).fields[0] === 'database' ? DATABASE_ADVICE : REMOTE_ADVICE;
}

export const LOOP_IO_HINTS: readonly RuleHint[] = [
  { tool: RULES_TOOL, rules: [IO_IN_LOOP], describe, allowed },
  {
    tool: RULES_TOOL,
    rules: [EARLY_WAIT_ON_STARTED_WORK],
    describe: (subject) =>
      `\`${subject}\` is awaited before independent work that does not use its result`,
    allowed:
      'Move the wait to where the result is first used, so that the independent work overlaps with the task. An exception fits only when the later work relies on the task having finished (shared state, a file or row it writes, a required order).',
  },
];
