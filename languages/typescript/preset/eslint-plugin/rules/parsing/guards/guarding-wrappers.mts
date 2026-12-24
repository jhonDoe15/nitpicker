import type TypeScript from 'typescript';
import { functionInScope, type ImportedFunction } from '../../analysis/imported/declarations.mts';
import { ts } from '../../typed/typescript-views.mts';

const MAX_WRAPPERS = 3;

function nodesOf(root: TypeScript.Node): TypeScript.Node[] {
  const nodes = [root];
  for (const node of nodes) {
    ts.forEachChild(node, (child) => {
      nodes.push(child);
    });
  }
  return nodes;
}

function catches(statement: TypeScript.TryStatement): boolean {
  const handler = statement.catchClause;
  return handler !== undefined && !nodesOf(handler.block).some(ts.isThrowStatement);
}

function runsInTry(call: TypeScript.Node, body: TypeScript.Node): boolean {
  for (let node = call; node !== body; node = node.parent) {
    const { parent } = node;
    if (ts.isFunctionLike(node)) {
      return false;
    }
    if (ts.isTryStatement(parent) && parent.tryBlock === node && catches(parent)) {
      return true;
    }
  }
  return false;
}

type Passed = { readonly target: ImportedFunction; readonly index: number };

function passedOn(use: TypeScript.Identifier, file: string): Passed | undefined {
  const call = use.parent;
  if (!ts.isCallExpression(call) || !ts.isIdentifier(call.expression)) {
    return undefined;
  }
  const index = call.arguments.indexOf(use);
  const target = functionInScope(use.getSourceFile(), file, call.expression.text);
  return index >= 0 && target !== undefined ? { target, index } : undefined;
}

export function guardsCallback(wrapper: ImportedFunction, index: number, depth = 0): boolean {
  const { declaration, file } = wrapper;
  const parameter = declaration.parameters[index]?.name;
  const { body } = declaration;
  if (depth >= MAX_WRAPPERS || body === undefined || parameter === undefined) {
    return false;
  }
  if (!ts.isIdentifier(parameter)) {
    return false;
  }
  const uses = nodesOf(body).filter(
    (node): node is TypeScript.Identifier => ts.isIdentifier(node) && node.text === parameter.text,
  );
  return (
    uses.length > 0 &&
    uses.every((use) => {
      if (ts.isCallExpression(use.parent) && use.parent.expression === use) {
        return runsInTry(use.parent, body);
      }
      const passed = passedOn(use, file);
      return passed !== undefined && guardsCallback(passed.target, passed.index, depth + 1);
    })
  );
}
