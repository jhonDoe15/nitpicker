import { textAt } from '../../reuse/source/jvm-members.mts';
import { partnerAt } from '../hidden-fields/own-regions.mts';
import { frameAt } from '../max-value-sums/source/source-file.mts';
import { callTarget } from './overloads.mts';
import type { Frame, SourceFile, Span } from '../max-value-sums/sum-types.mts';

export type Call = {
  readonly line: number;
  readonly index: number;
  readonly source: Frame;
  readonly target: Frame;
  readonly plain: boolean;
};

const NOT_CALLEES = new Set([
  'new',
  'fun',
  'this',
  'super',
  'if',
  'for',
  'while',
  'when',
  'switch',
]);
const QUALIFIER_END = 3;
const DEFERRING = new Set([
  'schedule',
  'submit',
  'execute',
  'invokeLater',
  'runLater',
  'runAsync',
  'supplyAsync',
  'scheduleAtFixedRate',
  'scheduleWithFixedDelay',
  'addListener',
  'addEventListener',
  'addShutdownHook',
  'postDelayed',
  'subscribe',
  'invokeLater',
  'setTimeout',
]);

function framesByName(source: SourceFile): Map<string, Frame[]> {
  return Map.groupBy(source.frames, ({ name }) => name);
}

function isDeferred(source: SourceFile, index: number): boolean {
  const opens = [source.opener[index] ?? -1];
  for (const open of opens) {
    if (open < 0) {
      return false;
    }
    if (source.tokens[open]?.text === '(' && DEFERRING.has(source.tokens[open - 1]?.text ?? '')) {
      return true;
    }
    opens.push(source.opener[open] ?? -1);
  }
  return false;
}

const TYPE_TOKENS = new Set(['<', '>', ',', '[', ']', '?', '.', '&']);
const TYPE_SPAN = 6;
const CLASS_KEYWORDS = new Set(['class', 'object', 'record', 'enum', 'interface']);
const CLASS_HEADER = 30;
const TYPE_NAME = /^[A-Za-z_$][\w$]*$/;
const PACKAGE_PART = /^[a-z_][\w$]*$/;

function isTypeToken(source: SourceFile, index: number): boolean {
  const token = source.tokens[index];
  return token !== undefined && (token.kind === 'identifier' || TYPE_TOKENS.has(token.text));
}

type Declaration = { readonly name: string; readonly className: string };

function declaredAs(source: SourceFile, { name, className }: Declaration, scope: Span): boolean {
  const { tokens } = source;
  return tokens.slice(scope.from, scope.to).some((token, offset) => {
    const index = scope.from + offset;
    if (token.text !== name || tokens[index - 1]?.text === '.') {
      return false;
    }
    const before = tokens.slice(Math.max(0, index - TYPE_SPAN), index);
    const lead = before.findLastIndex((_, at) => !isTypeToken(source, index - before.length + at));
    const typed = before.slice(lead + 1).some(({ text }) => text === className);
    const after =
      tokens[index + 1]?.text === ':' ? tokens.slice(index + 2, index + 2 + TYPE_SPAN) : [];
    const kotlinTyped = after.some(({ text }) => text === className);
    return (typed && tokens[index + 1]?.text !== ':') || kotlinTyped;
  });
}

type OwnClass = { readonly name: string; readonly scope: Span };

function classAt(source: SourceFile, open: number): OwnClass | undefined {
  const header = source.tokens.slice(Math.max(0, open - CLASS_HEADER), open);
  const keyword = header.findLastIndex(({ text }) => CLASS_KEYWORDS.has(text));
  const name = textAt(header, keyword + 1);
  const declared = textAt(header, keyword - 1) !== '.' && TYPE_NAME.test(name);
  if (keyword < 0 || !declared || source.tokens[open]?.text !== '{') {
    return undefined;
  }
  const start = open - header.length + keyword;
  return { name, scope: { from: start, to: partnerAt(source, open) + 1 } };
}

function enclosingClasses(source: SourceFile, index: number): OwnClass[] {
  const classes: OwnClass[] = [];
  const opens = [source.opener[index] ?? -1];
  for (const open of opens) {
    if (open < 0) {
      return classes;
    }
    const found = classAt(source, open);
    if (found !== undefined) {
      classes.push(found);
    }
    opens.push(source.opener[open] ?? -1);
  }
  return classes;
}

function elementSources(source: SourceFile, index: number, receiver: string): string[] {
  const { tokens } = source;
  const found: string[] = [];
  const opens = [source.opener[index] ?? -1];
  for (const open of opens) {
    if (open < 0) {
      break;
    }
    const own =
      receiver === 'it' || (tokens[open + 1]?.text === receiver && tokens[open + 2]?.text === '->');
    if (tokens[open]?.text === '{' && own && tokens[open - 2]?.text === '.') {
      found.push(tokens[open - QUALIFIER_END]?.text ?? '');
    }
    opens.push(source.opener[open] ?? -1);
  }
  const loop = tokens.findIndex(
    (token, at) => token.text === receiver && tokens[at + 1]?.text === 'in' && at < index,
  );
  return loop >= 0 ? [...found, tokens[loop + 2]?.text ?? ''] : found;
}

function isPackagePart(source: SourceFile, at: number): boolean {
  return PACKAGE_PART.test(textAt(source.tokens, at));
}

function qualifiedOwner(source: SourceFile, index: number, classes: readonly OwnClass[]): boolean {
  let at = index - 2;
  for (const owner of classes) {
    if (source.tokens[at]?.text !== owner.name) {
      return false;
    }
    if (source.tokens[at - 1]?.text !== '.') {
      return true;
    }
    at -= 2;
  }
  return classes.length > 0 && isPackagePart(source, at);
}

function declaredInOwners(
  source: SourceFile,
  index: number,
  { receiver, owners }: { receiver: string; owners: readonly OwnClass[] },
): boolean {
  return owners.some(
    ({ name: className, scope }) =>
      declaredAs(source, { name: receiver, className }, scope) ||
      elementSources(source, index, receiver).some((collection) =>
        declaredAs(source, { name: collection, className }, scope),
      ),
  );
}

type ReceiverUse = {
  readonly receiver: string;
  readonly classes: readonly OwnClass[];
  readonly qualified: boolean;
};

function receiverOwned(
  source: SourceFile,
  index: number,
  { receiver, classes, qualified }: ReceiverUse,
): boolean {
  if (source.kotlin && (qualified || classes.some(({ name }) => name === receiver))) {
    return !qualified;
  }
  if (qualified || classes[0]?.name === receiver) {
    return qualifiedOwner(source, index, classes);
  }
  const owners = source.kotlin ? classes : classes.slice(0, 1);
  return declaredInOwners(source, index, { receiver, owners });
}

function sameClassReceiver(source: SourceFile, index: number, caller: Frame): boolean {
  const receiver = source.tokens[index - 2];
  if (receiver?.kind !== 'identifier') {
    return false;
  }
  return receiverOwned(source, index, {
    receiver: receiver.text,
    classes: enclosingClasses(source, caller.open),
    qualified: textAt(source.tokens, index - QUALIFIER_END) === '.',
  });
}

function ownCall(source: SourceFile, index: number, caller: Frame): boolean {
  const { tokens } = source;
  const before = tokens[index - 1]?.text;
  const receiver = tokens[index - 2]?.text;
  if (before !== '.') {
    return true;
  }
  if (receiver === 'this') {
    return tokens[index - QUALIFIER_END]?.text !== '.';
  }
  return sameClassReceiver(source, index, caller);
}

function isPlain(source: SourceFile, index: number, caller: Frame): boolean {
  const before = source.tokens[index - 1]?.text;
  const own = before !== '.' || source.tokens[index - 2]?.text === 'this';
  return own && (source.opener[index] ?? -1) === caller.body.from - 1;
}

export function callsOf(source: SourceFile): Call[] {
  const byName = framesByName(source);
  const opens = new Set(source.frames.map(({ open }) => open));
  return source.tokens.flatMap((token, index): Call[] => {
    const open = index + 1;
    const frames = byName.get(token.text);
    const previous = source.tokens[index - 1]?.text ?? '';
    if (
      frames === undefined ||
      source.tokens[open]?.text !== '(' ||
      opens.has(open) ||
      NOT_CALLEES.has(previous) ||
      isDeferred(source, index)
    ) {
      return [];
    }
    const caller = frameAt(source, index);
    if (caller === undefined || !ownCall(source, index, caller)) {
      return [];
    }
    const local = source.kotlin
      ? frames
      : frames.filter(
          ({ open: declaration }) => source.opener[declaration] === source.opener[caller.open],
        );
    const target = callTarget(source, caller, { frames: local, open });
    return target === undefined
      ? []
      : [
          {
            line: token.line,
            index,
            source: caller,
            target,
            plain: isPlain(source, index, caller),
          },
        ];
  });
}
