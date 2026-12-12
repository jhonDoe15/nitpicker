import {
  LIST_USED_AS_SET,
  PER_ITEM_CACHE_GROWTH,
  LINEAR_LOOKUP_IN_LOOP,
  NULL_VALUED_INPUT_KEY,
  MISSING_KEY_SUBSCRIPT,
} from '../../../catalog/rules/ids/runtime-rule-ids.mts';
import { RULES_TOOL } from '../../../catalog/rules/rules-tool.mts';
import type { RuleHint } from '../hint-types.mts';

const EXCEPTION =
  'An exception fits only for a list that always stays a handful of items, or items that cannot be hashed.';

function lookupParts(subject = 'the list:.key') {
  const separator = subject.indexOf(':');
  return { receiver: subject.slice(0, separator), key: subject.slice(separator + 1) };
}

function nullKeyDescribe(subject = ''): string {
  const [form = '', text = subject, number] = subject.split('|');
  if (form === 'in') {
    return `\`${text}\` is also true when the key is present with \`null\`, and the read after it then gets \`None\``;
  }
  if (form === 'setdefault') {
    return `\`${text}\` stores the default only when the key is missing: a key present with \`null\` keeps \`None\``;
  }
  const zero =
    number === undefined
      ? ''
      : ', and `or 0` would also replace a real `0`, so test for `None` instead';
  return `\`${text}\` falls back to its default only when the key is missing: a key sent with \`null\` returns \`None\`, which then reaches code that expects a value${zero}`;
}

const MISSING_KEY_CAUSES: Readonly<Record<string, string>> = {
  request: 'a session that expired or a cookie, header or parameter the client left out',
  token: 'a token header that lacks the key, read before the token is rejected',
  remote: 'a remote document that lacks the key',
  coordinator: 'a device that left the refreshed data',
};

function missingKeyDescribe(subject = ''): string {
  const separator = subject.indexOf('|');
  const cause = MISSING_KEY_CAUSES[subject.slice(0, separator)] ?? 'a key that is not there';
  return `\`${subject.slice(separator + 1)}\` raises \`KeyError\` for ${cause}, and the request or the update fails with it`;
}

export const CONTAINER_HINTS: readonly RuleHint[] = [
  {
    tool: RULES_TOOL,
    rules: [LIST_USED_AS_SET],
    describe: (subject) =>
      `\`${subject}\` gets \`append\` and is searched with \`in\` inside a loop or a nested function, so every search scans the whole list`,
    allowed: `Keep it in a \`set()\` (\`add\`, \`in\`), or a \`dict\` used as an ordered set when the order matters (\`seen[item] = None\`, \`list(seen)\`). ${EXCEPTION}`,
  },
  {
    tool: RULES_TOOL,
    rules: [PER_ITEM_CACHE_GROWTH],
    describe: (subject) =>
      `\`${subject}\` gets one entry per item of a loop, is read back only for the same item and is never emptied, so it grows with the number of items instead of staying at the size of one (it matters when the loop is long and the cached value is large)`,
    allowed:
      'Keep the value in a local of the loop body, or `pop` the entry when the item is done. A cache meant to serve later calls needs a size bound (`functools.lru_cache(maxsize=n)`).',
  },
  {
    tool: RULES_TOOL,
    rules: [LINEAR_LOOKUP_IN_LOOP],
    describe: (subject) =>
      `\`${lookupParts(subject).receiver}\` is scanned for one \`item${lookupParts(subject).key}\` on every pass of the loop, and it does not change in between`,
    allowed: (subject) =>
      `Build a \`dict\` once before the loop (\`{item${lookupParts(subject).key}: item for item in ${lookupParts(subject).receiver}}\`) and use \`get\` or \`in\`. ${EXCEPTION}`,
  },
  {
    tool: RULES_TOOL,
    rules: [NULL_VALUED_INPUT_KEY],
    describe: nullKeyDescribe,
    allowed:
      'Treat a null value like a missing key. Use `body.get("alt") or ""` only when the default is the empty value of the type (`""`, `[]`, `{}`); where `0` or `False` is a valid value, test `value if (value := body.get("n")) is not None else 0`. Replace `"k" in body` by `body.get("k") is not None`. A pydantic model or `TypedDict` that rejects null states it once.',
  },
  {
    tool: RULES_TOOL,
    rules: [MISSING_KEY_SUBSCRIPT],
    describe: missingKeyDescribe,
    allowed:
      'Read it with `.get(key)` and handle the missing case: `plan = request.session.get(KEY)`, then `if plan is None: return redirect(...)`; for a coordinator, `device = self.coordinator.data.get(self._device_id)` and `return device.temperature if device is not None else None`. A `key in mapping` test before the read or a `try` that catches `KeyError` also fits; a pydantic model or `TypedDict` states the keys once.',
  },
];
