import { readFileSync } from 'node:fs';
import { decodedText } from '../../../../../../shared/source-text/encoding/marked-text.mts';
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

type NamedDeclaration =
  | TypeScript.FunctionDeclaration
  | TypeScript.ClassDeclaration
  | TypeScript.InterfaceDeclaration
  | TypeScript.TypeAliasDeclaration
  | TypeScript.EnumDeclaration
  | TypeScript.VariableDeclaration
  | TypeScript.MethodDeclaration
  | TypeScript.PropertyDeclaration
  | TypeScript.PropertySignature
  | TypeScript.MethodSignature
  | TypeScript.EnumMember
  | TypeScript.GetAccessorDeclaration;

const NAMED_KINDS = new Set<TypeScript.SyntaxKind>([
  ts.SyntaxKind.FunctionDeclaration,
  ts.SyntaxKind.ClassDeclaration,
  ts.SyntaxKind.InterfaceDeclaration,
  ts.SyntaxKind.TypeAliasDeclaration,
  ts.SyntaxKind.EnumDeclaration,
  ts.SyntaxKind.VariableDeclaration,
  ts.SyntaxKind.MethodDeclaration,
  ts.SyntaxKind.PropertyDeclaration,
  ts.SyntaxKind.PropertySignature,
  ts.SyntaxKind.MethodSignature,
  ts.SyntaxKind.EnumMember,
  ts.SyntaxKind.GetAccessor,
]);

function isNamedDeclaration(node: Node): node is NamedDeclaration {
  return NAMED_KINDS.has(node.kind);
}

function declaredName(node: Node): string | undefined {
  const name = isNamedDeclaration(node) ? node.name : undefined;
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
    decodedText(readFileSync(file)),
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

function emptyDeprecation(text: string): string | undefined {
  const groups = DEPRECATED_MESSAGE.exec(text)?.groups;
  const name = groups?.['name'];
  const empty = groups?.['reason'];
  return name === undefined || empty === undefined || !EMPTY_LINK.test(empty) ? undefined : name;
}

export function repairedDeprecationMessage(
  report: Report,
  parsedFiles: ParsedFiles,
): string | undefined {
  const name = emptyDeprecation(report.text);
  if (name === undefined) {
    return undefined;
  }
  const text = deprecationText(report, name, parsedFiles);
  const reason = text === undefined ? '' : rendered(text);
  return reason === '' ? undefined : `\`${name}\` is deprecated. ${reason}`;
}
