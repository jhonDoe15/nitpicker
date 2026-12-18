import {
  hasGeneratorHeader,
  hasGeneratorMarker,
} from '../../conventions/generated/generator-marker.mts';

const LINE_COMMENT = /^(?:#(?:[\s#]|$)|\/\/)/u;
const BLOCK_START = '/*';
const BLOCK_END = '*/';
const DIRECTIVE = new RegExp(
  String.raw`(?:^|\s)(?:\/\/|\/\*|\{\/\*|#)\s*(?:` +
    [
      String.raw`eslint-(?:disable|enable)`,
      String.raw`oxlint-(?:disable|enable)`,
      String.raw`prettier-ignore`,
      String.raw`biome-ignore`,
      String.raw`@ts-(?:expect-error|ignore|nocheck)`,
      String.raw`(?:istanbul|c8|v8) ignore`,
      String.raw`noqa\b`,
      String.raw`type:\s*ignore`,
      String.raw`pyright:`,
      String.raw`nolint\b`,
      String.raw`NOSONAR\b`,
      String.raw`CHECKSTYLE[:.]`,
      String.raw`@formatter:`,
      String.raw`spotless:`,
    ].join('|') +
    ')',
  'u',
);

export function isGeneratedText(text: string): boolean {
  return hasGeneratorMarker(text) || hasGeneratorHeader(text);
}

type BlockState = 'inside' | 'outside' | 'code';

function plainLineState(line: string): BlockState {
  return line === '' || LINE_COMMENT.test(line) ? 'outside' : 'code';
}

function blockLineState(rest: string): BlockState {
  const end = rest.indexOf(BLOCK_END);
  if (end === -1) {
    return 'inside';
  }
  return rest.slice(end + BLOCK_END.length).trim() === '' ? 'outside' : 'code';
}

function nextBlockState(line: string, inBlock: boolean): BlockState {
  const opened = !inBlock && line.startsWith(BLOCK_START);
  if (!(inBlock || opened)) {
    return plainLineState(line);
  }
  return blockLineState(opened ? line.slice(BLOCK_START.length) : line);
}

export function leadingCommentLines(lines: readonly string[]): number {
  let inBlock = false;
  let count = 0;
  for (const raw of lines) {
    const next = nextBlockState(raw.trim(), inBlock);
    if (next === 'code') {
      return count;
    }
    inBlock = next === 'inside';
    count += 1;
  }
  return count;
}

export function withoutDirectiveComment(line: string): string {
  const directive = DIRECTIVE.exec(line);
  if (directive === null) {
    return line;
  }
  const comment = line.slice(directive.index).trimStart();
  const end = comment.indexOf(BLOCK_END);
  const after = end === -1 ? '' : comment.slice(end + BLOCK_END.length).replace(/^\}/u, '');
  return after.trim() === '' ? line.slice(0, directive.index).trimEnd() : line;
}
