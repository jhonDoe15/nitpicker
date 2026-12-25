import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../../typed/node-views.mts';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import { isFunction, unwrapped, type FunctionNode } from '../../typed/syntax-views.mts';

const componentWrappers = new Set(['memo', 'forwardRef', 'observer']);
const capitalized = /^[A-Z]/u;

const hookLabel = /^use[A-Z0-9]/u;
const serverFile = /(?:^|[/.-])server(?:[/.-]|$)/u;

export function isComponentName(label: string | undefined): boolean {
  return label !== undefined && capitalized.test(label);
}

export function isHookName(label: string | undefined): boolean {
  return label !== undefined && hookLabel.test(label);
}

export function isServerFile(filename: string): boolean {
  return serverFile.test(filename);
}

export function functionLabel(fn: TSESTree.Node): string | undefined {
  const named = nameOf('id' in fn && fn.id);
  return named ?? declaredThrough(fn.parent);
}

function declaredThrough(first: TSESTree.Node | undefined): string | undefined {
  const owners: (TSESTree.Node | undefined)[] = [first];
  for (const owner of owners) {
    if (
      owner?.type === AST_NODE_TYPES.CallExpression &&
      componentWrappers.has(String(nameOf(unwrapped(owner.callee))))
    ) {
      owners.push(owner.parent);
    } else {
      return owner?.type === AST_NODE_TYPES.VariableDeclarator ? nameOf(owner.id) : undefined;
    }
  }
  return undefined;
}

export function enclosingComponent(
  node: TSESTree.Node,
): { readonly fn: FunctionNode; readonly name: string } | undefined {
  for (const ancestor of ancestorsOf(node)) {
    const label = isFunction(ancestor) ? functionLabel(ancestor) : undefined;
    if (isFunction(ancestor) && label !== undefined && capitalized.test(label)) {
      return { fn: ancestor, name: label };
    }
  }
  return undefined;
}
