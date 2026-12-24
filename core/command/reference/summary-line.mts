import { plainText } from '../../../shared/reference/facts.mts';
import type { RuleEntry } from '../../../shared/reference/typed/entry-types.mts';

const FIRST_SENTENCE = /^.*?[.!?](?=\s|$)/su;

export function summaryLine(entry: RuleEntry, root: string | undefined): string {
  const sentence = FIRST_SENTENCE.exec(entry.summary)?.[0] ?? entry.summary;
  return `${entry.id}  ${plainText(sentence.replaceAll(/\s+/gu, ' '), root)}`;
}
