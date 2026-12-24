import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { resolveConstant, type SourceContext } from '../../analysis/constant-resolution.mts';
import { staticText } from '../../child-heaps/child-calls.mts';
import { namesAFolder, usesIndex, writes } from './writes.mts';

type Verdict = 'writes' | 'unknown' | 'reads';
export type GitCommand = { readonly verdict: Verdict; readonly moved: boolean };

const WRITES = 'writes';
const VALUE_OPTIONS = new Set(['--git-dir', '--work-tree', '-C', '-c']);
const SEPARATORS = new Set(['&', '&&', ';', '|', '||']);
const SHELL_WORDS = /\d*[<>]+&?\s*\S+|&&|\|\||[;|&]|[^\s;|&<>]+/gu;
const ASSIGNMENT = /^\w+=/u;

function commandAt(
  words: readonly (string | undefined)[],
  index: number,
  { moved, ownRepository }: { readonly moved: boolean; readonly ownRepository: boolean },
): GitCommand {
  const word = words[index];
  if (word === undefined) {
    return { verdict: 'unknown', moved };
  }
  const rest = words.slice(index + 1);
  return {
    verdict: writes(word, rest) && (!ownRepository || usesIndex(word)) ? WRITES : 'reads',
    moved: moved || namesAFolder(word, rest),
  };
}

function classify(words: readonly (string | undefined)[]): GitCommand {
  let moved = false;
  let ownRepository = false;
  let value = false;
  for (const [index, word] of words.entries()) {
    if (value) {
      value = false;
    } else if (word?.startsWith('-')) {
      moved ||= word === '-C' && words[index + 1] !== '.';
      ownRepository ||= word.startsWith('--git-dir');
      value = VALUE_OPTIONS.has(word);
    } else {
      return commandAt(words, index, { moved, ownRepository });
    }
  }
  return { verdict: 'reads', moved };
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

function merged(earlier: GitCommand | undefined, command: GitCommand): GitCommand {
  if (earlier?.verdict === WRITES && command.verdict !== WRITES) {
    return earlier;
  }
  return earlier?.verdict === command.verdict
    ? { verdict: command.verdict, moved: earlier.moved || command.moved }
    : command;
}

export function isGit(program: string | undefined): boolean {
  return program === 'git' || program?.endsWith('/git') === true;
}

export function ofLine(line: string): GitCommand | undefined {
  const words = (line.match(SHELL_WORDS) ?? []).filter((word) => !/[<>]/u.test(word));
  let changedFolder = false;
  let found: GitCommand | undefined;
  for (const segment of segments(words)) {
    const start = segment.findIndex((word) => !ASSIGNMENT.test(word));
    const [program, ...rest] = start === -1 ? [] : segment.slice(start);
    changedFolder ||= program === 'cd';
    if (isGit(program)) {
      const command = classify(rest);
      found = merged(found, { verdict: command.verdict, moved: command.moved || changedFolder });
    }
  }
  return found;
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
