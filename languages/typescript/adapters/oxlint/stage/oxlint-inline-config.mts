import {
  closeSync,
  lstatSync,
  mkdirSync,
  openSync,
  readdirSync,
  readFileSync,
  readSync,
  symlinkSync,
  unlinkSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import type TypeScript from 'typescript';
import { typescriptApi } from '../../typed/typescript-program.mts';
import type { LintMessage } from '../plan/oxlint-shapes.mts';
import { textOf } from '../../../../../shared/values/readers.mts';
import { appendAll } from '../../../../../shared/lists/lists.mts';
import {
  beginsWithMark,
  decodedText,
  LONGEST_MARK,
} from '../../../../../shared/source-text/encoding/marked-text.mts';

const MARKER_LENGTH = 2;

export type Directive = {
  readonly comment: string;
  readonly start: number;
  readonly keywordEnd: number;
  readonly neutralizedAt: number;
  readonly neutralizer: string;
  readonly neutralizedLocation: string;
  readonly isEslint: boolean;
  readonly line: number;
  readonly column: number;
};

type StagedFile = { readonly stage: string; readonly projectRoot: string };

const ts = typescriptApi();

const TOGGLE_KEYWORD = /(?:eslint|oxlint)-(?:disable|enable)(?:-line|-next-line)?/u;
const LINE_DIRECTIVE = directivePattern(TOGGLE_KEYWORD);
const INVISIBLE_TO_OXLINT = '\uFEFF';
const RULE_TOKEN = /[\w@/-]+/gu;
const KEYWORDS = `${TOGGLE_KEYWORD.source}|eslint|eslint-env|globals?|exported`;
const BLOCK_DIRECTIVE = directivePattern(new RegExp(KEYWORDS, 'u'));
const DIRECTIVE_TEXT = new RegExp(String.raw`/[/*]\s*(?:${KEYWORDS})(?:\s|\*/|$)`, 'u');

export function directiveComments(text: string, fileName: string): Directive[] {
  if (!DIRECTIVE_TEXT.test(text)) {
    return [];
  }
  const sourceFile = ts.createSourceFile(fileName, text, ts.ScriptTarget.Latest, true);
  return commentRanges(sourceFile)
    .map((range) => directiveAt(sourceFile, range))
    .filter((directive) => directive !== undefined);
}

export function commentRanges(sourceFile: TypeScript.SourceFile): TypeScript.CommentRange[] {
  const ranges = new Map<number, TypeScript.CommentRange>();
  const text = sourceFile.text;
  const nodes: TypeScript.Node[] = [sourceFile];
  const jsxTexts: TypeScript.Node[] = [];
  for (const node of nodes) {
    if (node.kind === ts.SyntaxKind.JsxText) {
      jsxTexts.push(node);
    } else {
      addRanges(ranges, ts.getLeadingCommentRanges(text, node.getFullStart()));
    }
    addRanges(ranges, ts.getTrailingCommentRanges(text, node.getEnd()));
    appendAll(nodes, node.getChildren(sourceFile));
  }
  return [...ranges.values()]
    .filter(
      ({ pos }) => !jsxTexts.some((node) => pos >= node.getFullStart() && pos < node.getEnd()),
    )
    .sort((left, right) => left.pos - right.pos);
}

function addRanges(
  ranges: Map<number, TypeScript.CommentRange>,
  found: readonly TypeScript.CommentRange[] | undefined,
): void {
  for (const range of found ?? []) {
    ranges.set(range.pos, range);
  }
}

function directiveAt(
  sourceFile: TypeScript.SourceFile,
  range: TypeScript.CommentRange,
): Directive | undefined {
  const comment = sourceFile.text.slice(range.pos, range.end);
  const isLine = range.kind === ts.SyntaxKind.SingleLineCommentTrivia;
  const body = isLine ? comment.slice(MARKER_LENGTH) : comment.slice(MARKER_LENGTH, -MARKER_LENGTH);
  const match = (isLine ? LINE_DIRECTIVE : BLOCK_DIRECTIVE).exec(body);
  if (match === null) {
    return undefined;
  }
  const space = textOf(match.groups?.['space']);
  const keyword = textOf(match.groups?.['keyword']);
  const { line, character } = sourceFile.getLineAndCharacterOfPosition(range.pos);
  const keywordStart = range.pos + MARKER_LENGTH + space.length;
  const hasSpace = space.length > 0;
  const neutralizedAt = hasSpace ? keywordStart - 1 : keywordStart;
  const neutralized = sourceFile.getLineAndCharacterOfPosition(neutralizedAt);
  return {
    comment,
    start: range.pos,
    keywordEnd: keywordStart + keyword.length,
    neutralizedAt,
    neutralizer: hasSpace ? INVISIBLE_TO_OXLINT : '_',
    neutralizedLocation: `${String(neutralized.line + 1)}:${String(neutralized.character + 1)}`,
    isEslint: !keyword.startsWith('oxlint'),
    line: line + 1,
    column: character + 1,
  };
}

export function inlineConfigMessages(directives: readonly Directive[]): LintMessage[] {
  return directives
    .filter((directive) => directive.isEslint)
    .map((directive) => ({
      ruleId: undefined,
      severity: 1,
      message: `'${directive.comment.trim()}' has no effect because you have 'noInlineConfig' setting in your config.`,
      line: directive.line,
      column: directive.column,
    }));
}

export function withoutDirectives(text: string, directives: readonly Directive[]): string {
  let result = text;
  for (const { neutralizedAt, neutralizer } of directives) {
    result = `${result.slice(0, neutralizedAt)}${neutralizer}${result.slice(neutralizedAt + 1)}`;
  }
  return result;
}

export function withRenamedRules(
  text: string,
  directives: readonly Directive[],
  renames: ReadonlyMap<string, string>,
): string {
  let result = text;
  for (const directive of directives.filter(({ isEslint }) => isEslint).reverse()) {
    const keywordEnd = directive.keywordEnd - directive.start;
    const renamed = `${directive.comment.slice(0, keywordEnd)}${directive.comment
      .slice(keywordEnd)
      .replaceAll(RULE_TOKEN, (token) => renames.get(token) ?? token)}`;
    result = `${result.slice(0, directive.start)}${renamed}${result.slice(directive.start + directive.comment.length)}`;
  }
  return result;
}

export function overlayFile({
  stage,
  projectRoot,
  relativePath,
  content,
}: StagedFile & { readonly relativePath: string; readonly content: string }): void {
  const filePath = path.join(
    materializedDirectory({ stage, projectRoot, relativeDirectory: path.dirname(relativePath) }),
    path.basename(relativePath),
  );
  unlinkSync(filePath);
  writeFileSync(filePath, content);
}

/** The text of a file as the stage holds it: in UTF-8, without its byte order mark. */
export function textWithoutMark(file: string): string {
  return decodedText(readFileSync(file));
}

function hasByteOrderMark(file: string): boolean {
  const start = Buffer.alloc(LONGEST_MARK);
  const descriptor = openSync(file, 'r');
  try {
    readSync(descriptor, start);
  } finally {
    closeSync(descriptor);
  }
  return beginsWithMark(start);
}

/**
 * Stages the files that begin with a byte order mark without it, because the type-aware linters leave it out of
 * their offsets, and the files in UTF-16 as UTF-8, which is all oxlint reads.
 */
export function overlayMarkedFiles({
  stage,
  projectRoot,
  files,
}: StagedFile & { readonly files: readonly string[] }): void {
  for (const relativePath of files) {
    const file = path.join(projectRoot, relativePath);
    if (hasByteOrderMark(file)) {
      overlayFile({ stage, projectRoot, relativePath, content: textWithoutMark(file) });
    }
  }
}

export function materializedDirectory({
  stage,
  projectRoot,
  relativeDirectory,
}: StagedFile & { readonly relativeDirectory: string }): string {
  const segments = relativeDirectory.split('/').filter((segment) => segment !== '.');
  let stagePath = stage;
  let projectPath = projectRoot;
  for (const segment of segments) {
    stagePath = path.join(stagePath, segment);
    projectPath = path.join(projectPath, segment);
    if (lstatSync(stagePath).isSymbolicLink()) {
      materializeDirectory(stagePath, projectPath);
    }
  }
  return stagePath;
}

function materializeDirectory(stagePath: string, projectPath: string): void {
  unlinkSync(stagePath);
  mkdirSync(stagePath);
  for (const entry of readdirSync(projectPath)) {
    symlinkSync(path.join(projectPath, entry), path.join(stagePath, entry));
  }
}

function directivePattern(keywords: RegExp): RegExp {
  return new RegExp(String.raw`^(?<space>\s*)(?<keyword>${keywords.source})(?:\s|$)`, 'u');
}
