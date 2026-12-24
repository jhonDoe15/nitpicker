import { textAt } from '../../reuse/source/jvm-members.mts';
import { openerAt } from '../hidden-fields/own-regions.mts';
import type { BareSource } from '../max-value-sums/sum-types.mts';
import { shortened } from '../../../../../shared/values/text/cut.mts';

const MAX_SHOWN = 40;
const CALL_OPEN = 3;
const CALL_CLOSE = 4;

function shown(text: string): string {
  return shortened(text, MAX_SHOWN, '...');
}

function memberText(source: BareSource, index: number): string {
  const { tokens, partner } = source;
  const member = `${textAt(tokens, index)}.${textAt(tokens, index + 2)}`;
  const call = textAt(tokens, index + CALL_OPEN) === '(';
  const empty = call && partner[index + CALL_OPEN] === index + CALL_CLOSE;
  return shown(call ? `${member}(${empty ? '' : '...'})` : member);
}

function argumentText(source: BareSource, index: number): string {
  const { tokens, opener } = source;
  const name = textAt(tokens, index);
  const open = openerAt(source, index);
  const callee = tokens[open - 1];
  if (open < 0 || textAt(tokens, open) !== '(' || callee === undefined) {
    return name;
  }
  if (callee.text === 'for') {
    return `for (... : ${name})`;
  }
  return shown(callee.kind === 'identifier' ? `${callee.text}(...)` : name);
}

export function useText(source: BareSource, index: number): string {
  const { tokens } = source;
  const name = textAt(tokens, index);
  const after = tokens[index + 1]?.text;
  if (after === '[') {
    return `${name}[...]`;
  }
  if (after === '.' && tokens[index + 2] !== undefined) {
    return memberText(source, index);
  }
  return after === '!!' ? `${name}!!` : argumentText(source, index);
}
