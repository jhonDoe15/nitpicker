import { textAt } from '../../../reuse/source/jvm-members.mts';
import { openerAt } from '../../hidden-fields/own-regions.mts';
import type { SourceFile } from '../../max-value-sums/sum-types.mts';

const COPYING_TYPES = new Set([
  'ArrayList',
  'LinkedList',
  'HashSet',
  'LinkedHashSet',
  'TreeSet',
  'HashMap',
  'LinkedHashMap',
  'TreeMap',
  'ArrayDeque',
  'PriorityQueue',
  'String',
]);
const COPYING_CALLS = /^(?:unmodifiable\w+|synchronized\w+|copyOf|addAll|putAll)$/u;
export function copyingCall(source: SourceFile, at: number): string | undefined {
  const { tokens, opener } = source;
  const open = openerAt(source, at);
  const direct = textAt(tokens, at - 1) === '(' && textAt(tokens, at + 1) === ')';
  const name =
    textAt(tokens, open - 1) === '>'
      ? tokens.slice(0, open - 1).findLastIndex((token) => token.text === '<') - 1
      : open - 1;
  const callee = textAt(tokens, name);
  const constructs = textAt(tokens, name - 1) === 'new';
  const copies = constructs ? COPYING_TYPES.has(callee) : COPYING_CALLS.test(callee);
  return direct && copies && textAt(tokens, open) === '('
    ? `${constructs ? 'new ' : ''}${callee}`
    : undefined;
}
