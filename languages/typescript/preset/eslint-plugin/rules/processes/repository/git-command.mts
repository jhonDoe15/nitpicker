import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { resolveConstant, type SourceContext } from '../../analysis/constant-resolution.mts';
import { staticText } from '../../child-heaps/child-calls.mts';
import { writes } from './writes.mts';

export type Verdict = 'writes' | 'unknown' | 'reads';
export type GitCommand = { readonly verdict: Verdict; readonly moved: boolean };

const VALUE_OPTIONS = new Set(['-C', '-c']);
const SEPARATORS = new Set(['&&', '||', ';', '|']);

function classify(words: readonly (string | undefined)[]): GitCommand {
  let index = 0;
  let moved = false;
  for (let word = words[index]; word !== undefined; word = words[index]) {
    if (!word.startsWith('-')) {
      return { verdict: writes(word, words.slice(index + 1)) ? 'writes' : 'reads', moved };
    }
    moved ||= word === '-C';
    index += VALUE_OPTIONS.has(word) ? 2 : 1;
  }
  return { verdict: index < words.length ? 'unknown' : 'reads', moved };
}

function segments(words: readonly string[]): string[][] {
  const found: string[][] = [[]];
  for (const word of words) {
    if (SEPARATORS.has(word)) {
      found.push([]);
    } else {
      found.at(-1)?.push(word);
    }
  }
  return found;
}

export function ofLine(line: string): GitCommand | undefined {
  const commands = segments(line.split(/\s+/u).filter(Boolean))
    .filter((segment) => segment[0] === 'git')
    .map((segment) => classify(segment.slice(1)));
  const first = commands.find((command) => command.verdict === 'writes') ?? commands.at(-1);
  return first && { verdict: first.verdict, moved: commands.some((command) => command.moved) };
}

export function ofList(context: SourceContext, list: TSESTree.Node | undefined): GitCommand {
  const resolved = resolveConstant(context, list);
  if (resolved?.type !== AST_NODE_TYPES.ArrayExpression) {
    return { verdict: 'unknown', moved: false };
  }
  return classify(
    resolved.elements.map((element) =>
      element === null ? undefined : staticText(context, element),
    ),
  );
}
