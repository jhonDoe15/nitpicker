import {
  PAIR_SPLIT_DROPS_REST,
  DELIMITED_LOOKUP_KEY,
  HOST_PORT_COLON_SPLIT,
} from '../../../catalog/rules/ids/code-rule-ids.mts';
import { RULES_TOOL } from '../../../catalog/rules/rules-tool.mts';
import type { RuleHint } from '../hint-types.mts';

export const TEXT_SPLIT_HINTS: readonly RuleHint[] = [
  {
    tool: RULES_TOOL,
    rules: [PAIR_SPLIT_DROPS_REST],
    describe: (subject) =>
      `\`${subject}\` splits on every separator and keeps the second part, which silently drops everything ` +
      `after the next separator (a URL, a message with several colons, base64 padding)`,
    allowed:
      'Split once: `key, _, value = text.partition(":")` or `text.split(":", 1)`; or reject any other part ' +
      'count (`key, value = text.split(":")` raises on a third part).',
  },
  {
    tool: RULES_TOOL,
    rules: [DELIMITED_LOOKUP_KEY],
    describe: (subject) =>
      `The key \`${subject}\` joins two strings with a delimiter, so \`"a-b"\` with \`"c"\` and \`"a"\` ` +
      `with \`"b-c"\` give the same key and one entry overwrites or finds the other`,
    allowed:
      'Key by a tuple (`(tenant, name)`) or a frozen dataclass or `NamedTuple`, or escape the parts first.',
  },
  {
    tool: RULES_TOOL,
    rules: [HOST_PORT_COLON_SPLIT],
    describe: (subject) =>
      `\`${subject}\` is split on \`:\` as a host, but an IPv6 literal (\`[::1]:3000\`) has colons of its ` +
      `own, so the host becomes \`[\` and the port is lost or wrong`,
    allowed:
      'Parse it: `urllib.parse.urlsplit("//" + host)` and read `.hostname` and `.port`, or `ipaddress.ip_address` ' +
      'for a bare address.',
  },
];
