import type TypeScript from 'typescript';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { importSpecifier, keptImport } from '../imports/retarget.mts';
import { referencesTo } from '../model/module-references.mts';
import type { ImporterReference } from '../model/reference-types.mts';
import type {
  FixContext,
  Planned,
  Project,
  ProjectEdit,
  ReplaceEdit,
} from '../typed/project-types.mts';
import { declined, replaceEdit } from '../typed/project-views.mts';
import { appendAll } from '../../../../../shared/lists/lists.mts';

import { quoted } from '../../recipes/core/expressions/string-literals.mts';

const ts = typescriptApi();

type Repoint = { readonly target: string; readonly symbols: readonly string[] };

function withoutElements<T>(elements: Iterable<T>, dropped: Iterable<T>): T[] {
  const removed = new Set(dropped);
  return [...elements].filter((element) => !removed.has(element));
}

type NamedImport = {
  readonly node: TypeScript.ImportDeclaration;
  readonly clause: TypeScript.ImportClause;
  readonly bindings: TypeScript.NamedImports;
};

function namedImport({ kind, node }: ImporterReference): NamedImport | undefined {
  if (kind !== 'import' || !ts.isImportDeclaration(node)) {
    return undefined;
  }
  const clause = node.importClause;
  const bindings = clause?.namedBindings;
  return clause !== undefined && bindings !== undefined && ts.isNamedImports(bindings)
    ? { node, clause, bindings }
    : undefined;
}

function repointEdit(
  context: FixContext,
  project: Project,
  { reference, target, symbols }: Repoint & { readonly reference: ImporterReference },
): Planned<ReplaceEdit> {
  const { importer } = reference;
  const named = namedImport(reference);
  if (named === undefined) {
    return declined(`${importer} refers to the module in a form --fix does not repoint`);
  }
  const { node, clause, bindings } = named;
  const moved = bindings.elements.filter((element) =>
    symbols.includes((element.propertyName ?? element.name).text),
  );
  if (moved.length === 0) {
    return { edits: [] };
  }
  if (!context.accepts(importer)) {
    return declined(`${importer} is outside the files --fix covers`);
  }
  const kept = withoutElements(bindings.elements, moved);
  const specifier = quoted(importSpecifier(project, importer, target), "'");
  const line = `import { ${moved.map((element) => element.getText()).join(', ')} } from ${specifier};`;
  const text = [keptImport(node, clause, kept), line].filter((part) => part !== '').join('\n');
  return { edits: [replaceEdit(importer, [node.getStart(), node.end], text)] };
}

export function repointImport(
  context: FixContext,
  project: Project,
  { from, target, symbols }: Repoint & { readonly from: string },
): Planned {
  const edits: ProjectEdit[] = [];
  for (const reference of referencesTo(project, from)) {
    const planned = repointEdit(context, project, { reference, target, symbols });
    if (planned.declined !== undefined) {
      return planned;
    }
    appendAll(edits, planned.edits);
  }
  return { edits };
}
