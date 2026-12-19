const NUMBERS = 'src/main/java/probe/Numbers.java';
const ALL = 'probe.Numbers.all(int, byte, int)';
const FIELDS = 'src/main/java/probe/P3Fields.java';
const SPOTBUGS = 'spotbugs';
const PREDICTABLE_RANDOM = 'PREDICTABLE_RANDOM';

export const ENGINE_GAPS: readonly Readonly<Record<string, string | number>>[] = [
  { tool: SPOTBUGS, rule: PREDICTABLE_RANDOM, path: NUMBERS, line: 8, symbol: ALL },
  { tool: SPOTBUGS, rule: PREDICTABLE_RANDOM, path: NUMBERS, line: 9, symbol: ALL },
  { tool: SPOTBUGS, rule: PREDICTABLE_RANDOM, path: NUMBERS, line: 12, symbol: ALL },
  {
    tool: SPOTBUGS,
    rule: 'REFLC_REFLECTION_MAY_INCREASE_ACCESSIBILITY_OF_CLASS',
    path: 'src/main/java/probe/P2Strings.java',
    line: 21,
    symbol: 'probe.P2Strings.make(Class)',
  },
  {
    tool: SPOTBUGS,
    rule: 'UUF_UNUSED_FIELD',
    path: FIELDS,
    symbol: 'probe.P3Fields.unusedPackage',
  },
  {
    tool: SPOTBUGS,
    rule: 'UUF_UNUSED_FIELD',
    path: FIELDS,
    symbol: 'probe.P3Fields.unusedPrivate',
  },
  {
    tool: SPOTBUGS,
    rule: 'FI_EMPTY',
    path: 'src/main/java/probe/V1Style.java',
    line: 78,
    symbol: 'probe.V1Style.finalize()',
  },
];
