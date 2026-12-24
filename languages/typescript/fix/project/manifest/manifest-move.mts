import type TypeScript from 'typescript';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { replaceEdit } from '../edits/text-edits.mts';
import type { ProjectEdit } from '../typed/project-types.mts';

type Entry = TypeScript.PropertyAssignment;
type Insertion = { readonly line: string; readonly indent: string; readonly eol: string };

const ts = typescriptApi();

function keyOf(property: TypeScript.ObjectLiteralElementLike): string {
  return ts.isPropertyAssignment(property) && ts.isStringLiteral(property.name)
    ? property.name.text
    : '';
}

function entriesOf(object: TypeScript.ObjectLiteralExpression): Entry[] {
  return object.properties.filter((property) => ts.isPropertyAssignment(property));
}

function propertyNamed(
  object: TypeScript.ObjectLiteralExpression,
  name: string,
): Entry | undefined {
  return entriesOf(object).find((property) => keyOf(property) === name);
}

function lineIndent(text: string, offset: number): string {
  const lineStart = text.lastIndexOf('\n', offset - 1) + 1;
  return text.slice(lineStart, offset).replace(/[^ \t].*$/su, '');
}

function removalOf(
  text: string,
  development: TypeScript.ObjectLiteralExpression,
  entry: Entry,
): ProjectEdit {
  const entries = entriesOf(development);
  const index = entries.indexOf(entry);
  if (entries.length === 1) {
    return replaceEdit('', [development.getStart(), development.end], '{}');
  }
  const following = entries[index + 1];
  return following === undefined
    ? replaceEdit('', [Number(entries[index - 1]?.end), entry.end], '')
    : replaceEdit(
        '',
        [
          entry.getStart() - lineIndent(text, entry.getStart()).length,
          following.getStart() - lineIndent(text, following.getStart()).length,
        ],
        '',
      );
}

function sectionInsertion(
  text: string,
  { developmentProperty, line, indent, eol }: Insertion & { developmentProperty: Entry },
): ProjectEdit {
  const outer = lineIndent(text, developmentProperty.getStart());
  const at = developmentProperty.getStart() - outer.length;
  const block = `${outer}"dependencies": {${eol}${indent}${line}${eol}${outer}},${eol}`;
  return replaceEdit('', [at, at], block);
}

function sortedSuccessor(properties: readonly Entry[], entry: Entry): Entry | undefined {
  const names = properties.map(keyOf);
  const sorted = names.join('\n') === names.toSorted().join('\n');
  return sorted ? properties.find((property) => keyOf(property) > keyOf(entry)) : undefined;
}

function memberInsertion(
  text: string,
  {
    object,
    runtime,
    entry,
    line,
    indent,
    eol,
  }: Insertion & { object: TypeScript.ObjectLiteralExpression; runtime: Entry; entry: Entry },
): ProjectEdit {
  const properties = entriesOf(object);
  if (properties.length === 0) {
    const outer = lineIndent(text, runtime.getStart());
    const body = `{${eol}${indent}${line}${eol}${outer}}`;
    return replaceEdit('', [object.getStart(), object.end], body);
  }
  const next = sortedSuccessor(properties, entry);
  if (next === undefined) {
    const end = Number(properties.at(-1)?.end);
    return replaceEdit('', [end, end], `,${eol}${indent}${line}`);
  }
  const at = next.getStart() - lineIndent(text, next.getStart()).length;
  return replaceEdit('', [at, at], `${indent}${line},${eol}`);
}

type Runtime = { readonly property: Entry; readonly object: TypeScript.ObjectLiteralExpression };

function insertionOf(
  text: string,
  {
    runtime,
    developmentProperty,
    entry,
    eol,
  }: { runtime: Runtime | undefined; developmentProperty: Entry; entry: Entry; eol: string },
): ProjectEdit {
  const line = `"${keyOf(entry)}": ${entry.initializer.getText()}`;
  const indent = lineIndent(text, entry.getStart());
  return runtime === undefined
    ? sectionInsertion(text, { developmentProperty, line, indent, eol })
    : memberInsertion(text, {
        object: runtime.object,
        runtime: runtime.property,
        entry,
        line,
        indent,
        eol,
      });
}

function manifestRoot(name: string, text: string): TypeScript.ObjectLiteralExpression | undefined {
  const sourceFile = ts.createSourceFile(
    name,
    text,
    ts.ScriptTarget.Latest,
    true,
    ts.ScriptKind.JSON,
  );
  const [first] = sourceFile.statements;
  const root =
    first !== undefined && ts.isExpressionStatement(first) ? first.expression : undefined;
  return root !== undefined && ts.isObjectLiteralExpression(root) ? root : undefined;
}

type Movable = {
  readonly development: TypeScript.ObjectLiteralExpression;
  readonly developmentProperty: Entry;
  readonly entry: Entry;
};

function movableEntry(
  root: TypeScript.ObjectLiteralExpression,
  packageName: string,
): Movable | undefined {
  const developmentProperty = propertyNamed(root, 'devDependencies');
  const development = developmentProperty?.initializer;
  if (
    developmentProperty === undefined ||
    development === undefined ||
    !ts.isObjectLiteralExpression(development)
  ) {
    return undefined;
  }
  const entry = propertyNamed(development, packageName);
  return entry === undefined ? undefined : { development, developmentProperty, entry };
}

function runtimeOf(root: TypeScript.ObjectLiteralExpression): Runtime | 'unusable' | undefined {
  const property = propertyNamed(root, 'dependencies');
  if (property === undefined) {
    return undefined;
  }
  const object = property.initializer;
  return ts.isObjectLiteralExpression(object) ? { property, object } : 'unusable';
}

export function moveToDependencies(
  name: string,
  text: string,
  packageName: string,
): ProjectEdit[] | undefined {
  const root = manifestRoot(name, text);
  if (root === undefined) {
    return undefined;
  }
  const movable = movableEntry(root, packageName);
  const runtime = runtimeOf(root);
  if (movable === undefined || runtime === 'unusable') {
    return undefined;
  }
  const { development, developmentProperty, entry } = movable;
  const eol = text.includes('\r\n') ? '\r\n' : '\n';
  const insertion = insertionOf(text, { runtime, developmentProperty, entry, eol });
  return [removalOf(text, development, entry), insertion].map((edit) => ({ ...edit, path: name }));
}
