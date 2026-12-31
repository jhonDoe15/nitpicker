import { textOf } from '../../../../../../shared/values/readers.mts';
import { typescriptApi } from '../../../typed/typescript-program.mts';
import { commentRanges } from '../../stage/oxlint-inline-config.mts';

type Span = { readonly start: number; readonly end: number };

export type DisableInterval = {
  readonly start: number;
  readonly stop: number;
  readonly prefix: string;
  readonly rule: string | undefined;
  readonly nameSpan: Span | undefined;
  readonly commentSpan: Span;
  readonly nextLine: boolean;
};

type Kind = 'disable' | 'disable-next-line' | 'disable-line' | 'enable';

type Matched = { readonly prefix: string; readonly kind: Kind; readonly rest: string };

type Named = { readonly name: string; readonly span: Span };

type Comment = { readonly outer: Span; readonly content: Span };

type Opened = {
  readonly start: number;
  readonly prefix: string;
  readonly outer: Span;
  readonly nameSpan?: Span;
};

type Build = {
  readonly text: string;
  readonly intervals: DisableInterval[];
  all: Opened | undefined;
  readonly rules: Map<string, Opened>;
};

const ts = typescriptApi();

const RUST_WHITESPACE =
  /^[\t\n\v\f\r \u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]$/u;

const LINE_TERMINATOR = /[\n\r\u2028\u2029]/u;

const PREFIXES = ['eslint', 'oxlint'];

function isWhitespace(character: string | undefined): boolean {
  return character !== undefined && RUST_WHITESPACE.test(character);
}

function trimmedStart(text: string): string {
  const characters = Array.from(text);
  const first = characters.findIndex((character) => !isWhitespace(character));
  return first === -1 ? '' : characters.slice(first).join('');
}

function endsDirective(rest: string): boolean {
  return rest === '' || isWhitespace(Array.from(rest)[0]);
}

function matchDirective(text: string): Matched | undefined {
  const prefix = PREFIXES.find((candidate) => text.startsWith(`${candidate}-`));
  if (prefix === undefined) {
    return undefined;
  }
  const after = text.slice(prefix.length + 1);
  if (after.startsWith('enable')) {
    const rest = after.slice('enable'.length);
    return endsDirective(rest) ? { prefix, kind: 'enable', rest } : undefined;
  }
  if (!after.startsWith('disable')) {
    return undefined;
  }
  const rest = after.slice('disable'.length);
  const kind = (['-next-line', '-line'] as const).find(
    (suffix) => rest.startsWith(suffix) && endsDirective(rest.slice(suffix.length)),
  );
  if (kind !== undefined) {
    return { prefix, kind: `disable${kind}`, rest: rest.slice(kind.length) };
  }
  return endsDirective(rest) ? { prefix, kind: 'disable', rest } : undefined;
}

type Token = { readonly character: string; readonly index: number };

function isDescriptionStart(characters: readonly string[], position: number): boolean {
  const next = characters[position + 1];
  return (
    characters[position] === '-' &&
    next !== undefined &&
    (next === '-' || (isWhitespace(characters[position - 1]) && isWhitespace(next)))
  );
}

function namesPart(text: string): Token[] {
  const characters = Array.from(text);
  const tokens: Token[] = [];
  let index = 0;
  for (const [position, character] of characters.entries()) {
    if (isDescriptionStart(characters, position)) {
      return tokens;
    }
    tokens.push({ character, index });
    index += character.length;
  }
  return tokens;
}

function isSeparator(character: string): boolean {
  return character === ',' || isWhitespace(character);
}

function ruleNames(text: string, offset: number): Named[] {
  const tokens = namesPart(text);
  const last = tokens.at(-1);
  const end = last === undefined ? 0 : last.index + last.character.length;
  return tokens
    .filter(
      ({ character }, position) =>
        !isSeparator(character) &&
        (position === 0 || isSeparator(textOf(tokens[position - 1]?.character))),
    )
    .map(({ index }) => {
      const stop = tokens.find((token) => token.index > index && isSeparator(token.character));
      return named(text, { start: index, end: stop?.index ?? end }, offset);
    });
}

function named(text: string, { start, end }: Span, offset: number): Named {
  return { name: text.slice(start, end), span: { start: start + offset, end: end + offset } };
}

function terminatorFrom(text: string, from: number): number {
  const found = text.slice(from).search(LINE_TERMINATOR);
  return found === -1 ? text.length : from + found;
}

function nextLineStop(text: string, from: number): number {
  const first = terminatorFrom(text, from);
  if (first === text.length) {
    return text.length;
  }
  const next = first + (text.startsWith('\r\n', first) ? 2 : 1);
  return terminatorFrom(text, next);
}

function lineStart(text: string, before: number): number {
  const lines = text.slice(0, before).split(LINE_TERMINATOR);
  return before - textOf(lines.at(-1)).length;
}

function add(build: Build, interval: DisableInterval): void {
  build.intervals.push(interval);
}

function lineIntervals(
  build: Build,
  { prefix, kind }: Matched,
  { comment, names }: { readonly comment: Comment; readonly names: readonly Named[] },
): void {
  const range =
    kind === 'disable-line'
      ? { start: lineStart(build.text, comment.content.start), stop: comment.content.start }
      : { start: comment.content.end, stop: nextLineStop(build.text, comment.outer.end) };
  const shared = { ...range, prefix, commentSpan: comment.outer, nextLine: true };
  if (names.length === 0) {
    add(build, { ...shared, rule: undefined, nameSpan: undefined });
  }
  for (const { name, span } of names) {
    add(build, { ...shared, rule: name, nameSpan: span });
  }
}

function closed(opened: Opened, rule: string | undefined, stop: number): DisableInterval {
  const { start, prefix, outer: commentSpan, nameSpan } = opened;
  return { start, stop, prefix, rule, nameSpan, commentSpan, nextLine: false };
}

function enableIntervals(build: Build, comment: Comment, names: readonly Named[]): void {
  const stop = comment.content.start;
  if (names.length === 0 && build.all !== undefined) {
    add(build, closed(build.all, undefined, stop));
    build.all = undefined;
  }
  for (const { name } of names) {
    const opened = build.rules.get(name);
    if (opened !== undefined) {
      build.rules.delete(name);
      add(build, closed(opened, name, stop));
    }
  }
}

function openIntervals(
  build: Build,
  prefix: string,
  { comment, names }: { readonly comment: Comment; readonly names: readonly Named[] },
): void {
  const opened = { start: comment.content.end, prefix, outer: comment.outer };
  if (names.length === 0) {
    build.all ??= opened;
  }
  for (const { name, span } of names) {
    if (!build.rules.has(name)) {
      build.rules.set(name, { ...opened, nameSpan: span });
    }
  }
}

function addComment(build: Build, comment: Comment): void {
  const text = build.text.slice(comment.content.start, comment.content.end);
  const matched = matchDirective(trimmedStart(text));
  if (matched === undefined) {
    return;
  }
  const names = ruleNames(matched.rest, comment.content.end - matched.rest.length);
  if (matched.kind === 'disable') {
    openIntervals(build, matched.prefix, { comment, names });
  } else if (matched.kind === 'enable') {
    enableIntervals(build, comment, names);
  } else {
    lineIntervals(build, matched, { comment, names });
  }
}

function closeLone(build: Build): void {
  const stop = build.text.length;
  if (build.all !== undefined) {
    add(build, closed(build.all, undefined, stop));
  }
  for (const [name, opened] of build.rules) {
    add(build, closed(opened, name, stop));
  }
}

function commentsOf(text: string, fileName: string): Comment[] {
  const sourceFile = ts.createSourceFile(fileName, text, ts.ScriptTarget.Latest, true);
  return commentRanges(sourceFile).map(({ pos, end, kind }) => {
    const isLine = kind === ts.SyntaxKind.SingleLineCommentTrivia;
    const content = { start: pos + 2, end: isLine ? end : end - 2 };
    return { outer: { start: pos, end }, content };
  });
}

/**
 * The disable intervals oxlint builds from a file's directive comments, in the order oxlint's
 * interval tree keeps them: by start, then stop, ties newest first (it inserts each before its
 * equals). Offsets are UTF-16 indices into `text`; oxlint uses UTF-8 bytes, but only compares
 * them, so the order holds. `fileName` decides whether the file is read as TSX.
 */
export function disableIntervals(text: string, fileName: string): DisableInterval[] {
  const build: Build = { text, intervals: [], all: undefined, rules: new Map() };
  for (const comment of commentsOf(text, fileName)) {
    addComment(build, comment);
  }
  closeLone(build);
  const added = build.intervals.map((interval, order) => ({ interval, order }));
  return added
    .sort(
      (left, right) =>
        left.interval.start - right.interval.start ||
        left.interval.stop - right.interval.stop ||
        right.order - left.order,
    )
    .map(({ interval }) => interval);
}
