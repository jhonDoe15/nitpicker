import { readFileSync } from 'node:fs';
import type TypeScript from 'typescript';
import { typescriptApi } from '../../../typed/typescript-program.mts';
import { scriptKind } from '../../syntax.mts';
import { importedFrom, moduleFile } from '../module-files.mts';
import { type Report, ancestorsOf } from '../report-nodes.mts';

type Node = TypeScript.Node;

const ts = typescriptApi();

const DEPRECATED_MESSAGE = /^`(?<name>[^`]+)` is deprecated\. (?<reason>.*)$/su;
const EMPTY_LINK = / {2}| [.,;:)]/u;
const LINK =
  /\{@link(?:code|plain)?\s+(?<target>[^\s|}]+)(?:[\s|]+(?<label>(?:[^\s|}][^}]*)?))?\}/gu;

function deprecatedTag(node: Node): TypeScript.JSDocTag | undefined {
  return ts.isSourceFile(node)
    ? undefined
    : ts.getJSDocTags(node).find((tag) => tag.tagName.text === 'deprecated');
}

export function isInsideDeprecatedDeclaration(report: Report): boolean {
  return ancestorsOf(report.node).some(
    (ancestor) => !ts.isParameter(ancestor) && deprecatedTag(ancestor) !== undefined,
  );
}

function declaredName(node: Node): string | undefined {
  if (!(
    ts.isFunctionDeclaration(node) ||
    ts.isClassDeclaration(node) ||
    ts.isInterfaceDeclaration(node) ||
    ts.isTypeAliasDeclaration(node) ||
    ts.isEnumDeclaration(node) ||
    ts.isVariableDeclaration(node) ||
    ts.isMethodDeclaration(node) ||
    ts.isPropertyDeclaration(node) ||
    ts.isPropertySignature(node) ||
    ts.isMethodSignature(node) ||
    ts.isEnumMember(node) ||
    ts.isGetAccessorDeclaration(node)
  )) {
    return undefined;
  }
  const { name } = node;
  return name !== undefined && ts.isIdentifier(name) ? name.text : undefined;
}

function deprecationIn(sourceFile: TypeScript.SourceFile, name: string): string | undefined {
  const pending: Node[] = [sourceFile];
  let earliest: { readonly position: number; readonly text: string } | undefined;
  for (const node of pending) {
    const tag = declaredName(node) === name ? deprecatedTag(node) : undefined;
    if (tag !== undefined && (earliest === undefined || node.pos < earliest.position)) {
      earliest = {
        position: node.pos,
        text: sourceFile.text.slice(tag.getStart(sourceFile), tag.end),
      };
    }
    ts.forEachChild(node, (child) => {
      pending.push(child);
    });
  }
  return earliest?.text;
}

type ParsedFiles = Map<string, TypeScript.SourceFile>;

function parsed(file: string, parsedFiles: ParsedFiles): TypeScript.SourceFile {
  const known = parsedFiles.get(file);
  if (known !== undefined) {
    return known;
  }
  const sourceFile = ts.createSourceFile(
    file,
    readFileSync(file, 'utf8'),
    ts.ScriptTarget.Latest,
    true,
    scriptKind(file),
  );
  parsedFiles.set(file, sourceFile);
  return sourceFile;
}

function rendered(tagText: string): string {
  return tagText
    .replace(/^@deprecated/u, '')
    .replaceAll(/\n\s*\*(?!\/)/gu, ' ')
    .replace(/\*\/\s*$/u, '')
    .replaceAll(LINK, (_, target: string, label: string | undefined) =>
      label === undefined || label.trim() === '' ? target : label.trim(),
    )
    .replaceAll(/\s+/gu, ' ')
    .trim();
}

function deprecationText(
  report: Report,
  name: string,
  parsedFiles: ParsedFiles,
): string | undefined {
  const local = deprecationIn(report.sourceFile, name);
  if (local !== undefined) {
    return local;
  }
  const specifier = importedFrom(report.sourceFile, name);
  const file = specifier === undefined ? undefined : moduleFile(report.absolutePath, specifier);
  return file === undefined ? undefined : deprecationIn(parsed(file, parsedFiles), name);
}

export function repairedDeprecationMessage(
  report: Report,
  parsedFiles: ParsedFiles,
): string | undefined {
  const groups = DEPRECATED_MESSAGE.exec(report.text)?.groups;
  const name = groups?.['name'];
  if (name === undefined || !EMPTY_LINK.test(groups?.['reason'] ?? '')) {
    return undefined;
  }
  const text = deprecationText(report, name, parsedFiles);
  const reason = text === undefined ? '' : rendered(text);
  return reason === '' ? undefined : `\`${name}\` is deprecated. ${reason}`;
}
