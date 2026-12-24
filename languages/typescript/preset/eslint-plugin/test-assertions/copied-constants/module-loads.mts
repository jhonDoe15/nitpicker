import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { literalText } from '../../rules/analysis/node/call-text.mts';
import { addToGroup } from '../../../../../../shared/lists/lists.mts';

export type ModuleLoad = {
  readonly specifier: string;
  readonly names: Map<string, string[]>;
  readonly whole: boolean;
};

const ACTUAL_LOADS = new Set(['requireActual', 'importActual']);

function isLoadCall(callee: TSESTree.Node): boolean {
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return callee.name === 'require';
  }
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    callee.property.type === AST_NODE_TYPES.Identifier &&
    ACTUAL_LOADS.has(callee.property.name)
  );
}

function keyName(key: TSESTree.Node): string {
  return key.type === AST_NODE_TYPES.Identifier ? key.name : String(Reflect.get(key, 'value'));
}

function destructuringPattern(
  load: TSESTree.CallExpression | TSESTree.ImportExpression,
): TSESTree.ObjectPattern | undefined {
  const holder = load.parent.type === AST_NODE_TYPES.AwaitExpression ? load.parent : load;
  const { parent } = holder;
  if (parent.type !== AST_NODE_TYPES.VariableDeclarator) {
    return undefined;
  }
  return parent.id.type === AST_NODE_TYPES.ObjectPattern ? parent.id : undefined;
}

function boundEntry(
  property: TSESTree.ObjectPattern['properties'][number],
): readonly [string, string] | undefined {
  if (property.type !== AST_NODE_TYPES.Property || property.computed) {
    return undefined;
  }
  const { value } = property;
  const bound = value.type === AST_NODE_TYPES.AssignmentPattern ? value.left : value;
  return bound.type === AST_NODE_TYPES.Identifier ? [keyName(property.key), bound.name] : undefined;
}

function boundNames(
  load: TSESTree.CallExpression | TSESTree.ImportExpression,
): Map<string, string[]> {
  const names = new Map<string, string[]>();
  for (const property of destructuringPattern(load)?.properties ?? []) {
    const entry = boundEntry(property);
    if (entry !== undefined) {
      addToGroup(names, ...entry);
    }
  }
  return names;
}

function boundLoad(specifier: string, names: Map<string, string[]>): ModuleLoad {
  return { specifier, names, whole: names.size === 0 };
}

function importEqualsLoad(node: TSESTree.TSImportEqualsDeclaration): ModuleLoad | undefined {
  const reference = node.moduleReference;
  const specifier =
    reference.type === AST_NODE_TYPES.TSExternalModuleReference && node.importKind !== 'type'
      ? literalText(reference.expression)
      : undefined;
  return specifier === undefined ? undefined : { specifier, names: new Map(), whole: true };
}

export function loadedModule(
  node: TSESTree.CallExpression | TSESTree.ImportExpression | TSESTree.TSImportEqualsDeclaration,
): ModuleLoad | undefined {
  if (node.type === AST_NODE_TYPES.ImportExpression) {
    const specifier = literalText(node.source);
    return specifier === undefined ? undefined : boundLoad(specifier, boundNames(node));
  }
  if (node.type === AST_NODE_TYPES.TSImportEqualsDeclaration) {
    return importEqualsLoad(node);
  }
  const specifier = isLoadCall(node.callee) ? literalText(node.arguments[0]) : undefined;
  return specifier === undefined ? undefined : boundLoad(specifier, boundNames(node));
}

export function importedModule(statement: TSESTree.ImportDeclaration): ModuleLoad {
  const names = new Map<string, string[]>();
  let whole = statement.specifiers.length === 0;
  for (const specifier of statement.specifiers) {
    if (specifier.type === AST_NODE_TYPES.ImportNamespaceSpecifier) {
      whole = true;
    } else if (specifier.type === AST_NODE_TYPES.ImportDefaultSpecifier) {
      names.set('default', [specifier.local.name]);
    } else if (specifier.importKind !== 'type') {
      const imported =
        specifier.imported.type === AST_NODE_TYPES.Identifier
          ? specifier.imported.name
          : specifier.imported.value;
      addToGroup(names, imported, specifier.local.name);
    }
  }
  return { specifier: statement.source.value, names, whole };
}
