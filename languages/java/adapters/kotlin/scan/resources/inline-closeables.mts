import { textOf } from '../../../../../../shared/values/readers.mts';
import { UNCLOSED_INLINE_RESOURCE } from '../../../../catalog/kotlin/rules/source-rule-names.mts';
import { afterGroup, closingIndex, inImport } from '../kotlin-source.mts';
import { LOOKBEHIND, chainStart, openedCloseables, segmentBefore } from './closeable-calls.mts';
import type { Scanned } from '../typed/scan-shapes.mts';
import type { Span } from '../typed/rule-shapes.mts';
import type { Opened, Segment } from './closeable-calls.mts';

type Use = { kind: string; span?: Span };

const NEXT_MEMBER = /^(?:\s|!|\?)*\.\s*([A-Za-z_]\w*)/;
const ARGUMENT_BEFORE = /[(,]\s*(?:[A-Za-z_]\w*\s*=\s*)?$/;
const ARGUMENT_AFTER = /^\s*[),]/;
const LOOP_SOURCE = /\bfor\s*\([\w\s,()]+?\bin\s*$/;
const CLOSING = new Set(['use', 'useLines', 'forEachLine', 'readLines', 'close']);
const MEMBER_WRAPPERS = new Set([
  'buffered',
  'bufferedReader',
  'bufferedWriter',
  'reader',
  'writer',
  'printWriter',
]);
const WRAPPERS = new Set([
  'BufferedReader',
  'BufferedWriter',
  'InputStreamReader',
  'OutputStreamWriter',
  'BufferedInputStream',
  'BufferedOutputStream',
  'GZIPInputStream',
  'GZIPOutputStream',
  'ZipInputStream',
  'ZipOutputStream',
  'JarInputStream',
  'JarOutputStream',
  'InflaterInputStream',
  'DeflaterOutputStream',
  'DataInputStream',
  'DataOutputStream',
  'ObjectInputStream',
  'ObjectOutputStream',
  'PrintWriter',
  'PrintStream',
  'Scanner',
  'LineNumberReader',
  'PushbackReader',
  'PushbackInputStream',
  'CheckedInputStream',
  'CheckedOutputStream',
  'DigestInputStream',
  'DigestOutputStream',
  'CipherInputStream',
  'CipherOutputStream',
  'requireNotNull',
  'checkNotNull',
]);
const OWNERS =
  /^(?:close\w*|register|exit|readValue|readTree|add\w*|put\w*|offer\w*|push|set[A-Z]\w*|listOf|of|ofNullable)$/;
const CLOSING_OWNERS = new Set(['FileCopyUtils']);

const INLINE_CLOSEABLE_MESSAGES = {
  [UNCLOSED_INLINE_RESOURCE]:
    'Close what this opens: `resource.inputStream.use { it.readBytes() }`, `FileInputStream(file).bufferedReader().use { it.readLine() }`, or a variable passed to `.use { }`. The closeable (a stream, reader, writer, channel, JAR or ZIP file, class loader or JDBC connection) is opened and used in the same expression, as the receiver of a call, an argument or a loop source, so nothing closes it: each call leaks a file handle or a connection, and on Windows the file stays locked. `readLines()`, `useLines { }` and `forEachLine { }` close the reader, and returning the closeable or passing it to a closeable wrapper that is closed also matches.',
};

function enclosingCall(code: string, start: number): number {
  const marks = [...code.slice(0, start).matchAll(/[()[\]{}]/g)].toReversed();
  let depth = 0;
  for (const { index, 0: mark } of marks) {
    if (depth === 0 && '([{'.includes(mark)) {
      return mark === '(' ? index : -1;
    }
    depth += ')]}'.includes(mark) ? 1 : -1;
  }
  return -1;
}

function argumentOwner(code: string, span: Span): Use {
  const open = enclosingCall(code, span.start);
  const callee = open === -1 ? undefined : segmentBefore(code, open);
  if (callee === undefined || callee.call) {
    return { kind: 'argument' };
  }
  if (WRAPPERS.has(callee.name)) {
    return {
      kind: 'wrapped',
      span: { start: chainStart(code, callee.start), end: closingIndex(code, open) + 1 },
    };
  }
  return { kind: takesOwnership(code, callee, open) ? 'owned' : 'argument' };
}

function takesOwnership(code: string, callee: Segment, open: number): boolean {
  const delegated = /(?<!\?):\s*$/.test(
    code.slice(Math.max(0, callee.start - LOOKBEHIND), callee.start),
  );
  const closedResult = NEXT_MEMBER.exec(code.slice(closingIndex(code, open) + 1))?.[1] === 'use';
  return (
    delegated ||
    closedResult ||
    OWNERS.test(callee.name) ||
    CLOSING_OWNERS.has(callee.qualifier ?? '')
  );
}

function memberEnd(code: string, from: number): number {
  return afterGroup(code, from, /^\s*(?:<[^<>()]*>\s*)?\(/);
}

function nextUse(code: string, span: Span): Use {
  const member = NEXT_MEMBER.exec(code.slice(span.end));
  if (member !== null) {
    if (CLOSING.has(textOf(member[1]))) {
      return { kind: 'owned' };
    }
    if (MEMBER_WRAPPERS.has(textOf(member[1]))) {
      return {
        kind: 'wrapped',
        span: { start: span.start, end: memberEnd(code, span.end + member[0].length) },
      };
    }
    return { kind: 'receiver' };
  }
  const before = code.slice(Math.max(0, span.start - LOOKBEHIND), span.start);
  if (ARGUMENT_BEFORE.test(before) && ARGUMENT_AFTER.test(code.slice(span.end))) {
    return argumentOwner(code, span);
  }
  return { kind: LOOP_SOURCE.test(before) ? 'loop' : 'owned' };
}

function inlineUse(code: string, opened: Opened): Span | undefined {
  const pending: { span: Span; use: Use }[] = [{ span: opened, use: nextUse(code, opened) }];
  for (const { use } of pending) {
    if (use.kind === 'wrapped' && use.span !== undefined) {
      pending.push({ span: use.span, use: nextUse(code, use.span) });
    }
  }
  const last = pending.at(-1);
  return last === undefined || last.use.kind === 'owned' ? undefined : last.span;
}

export function unclosedInlineResources(
  scanned: Scanned,
): { rule: string; offset: number; subject: string }[] {
  const { code, source } = scanned;
  const reported = new Set<number>();
  return openedCloseables(code).flatMap((opened) => {
    if (inImport(code, opened.start)) {
      return [];
    }
    const used = inlineUse(code, opened);
    if (used === undefined || reported.has(used.start)) {
      return [];
    }
    reported.add(used.start);
    const subject = source.slice(opened.start, opened.end).replaceAll(/\s+/g, ' ');
    return [{ rule: UNCLOSED_INLINE_RESOURCE, offset: opened.start, subject }];
  });
}

export const kotlinSourceRules = {
  messages: INLINE_CLOSEABLE_MESSAGES,
  main: [unclosedInlineResources],
};
