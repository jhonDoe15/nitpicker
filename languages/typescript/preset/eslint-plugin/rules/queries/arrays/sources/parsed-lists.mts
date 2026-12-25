import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode, resolveConstant } from '../../../analysis/constant-resolution.mts';
import { callName, staticKey, unwrapped } from '../../../security/security-values.mts';
import { nameOf } from '../../../typed/node-views.mts';
import { soleReturnedValue } from '../../../typed/syntax-views.mts';
import type { ChainScope } from '../../chains/chain-libraries.mts';
import { chainSteps, type Step } from '../../query-chains.mts';
import { sameSizeSource } from '../same-size.mts';

type MaybeNode = TSESTree.Node | undefined;

const PARSERS = new Set<string | undefined>(['parse', 'parseAsync']);
const SAFE_PARSERS = new Set<string | undefined>(['safeParse', 'safeParseAsync']);
const OBJECT_STEPS = new Set<string | undefined>([
  'object',
  'strictObject',
  'looseObject',
  'extend',
  'safeExtend',
]);
const LIMIT_STEPS = new Set<string | undefined>(['max', 'length']);
const TRANSFORM = 'transform';
const NEW_VALUE_STEPS = new Set<string | undefined>([TRANSFORM, 'pipe', 'preprocess']);
const ARRAY = 'array';
const MAX_PARTS = 5;

function isZod({ bindings }: ChainScope, root: MaybeNode): boolean {
  const source = bindings.get(String(nameOf(root)))?.source;
  return source === 'zod' || source?.startsWith('zod/') === true;
}

function ownField(object: MaybeNode, name: string): MaybeNode {
  const target = unwrapped(object);
  const properties = target?.type === AST_NODE_TYPES.ObjectExpression ? target.properties : [];
  const found = properties.findLast((property) => staticKey(property) === name);
  return found?.type === AST_NODE_TYPES.Property ? found.value : undefined;
}

function givenList(value: TSESTree.Node): TSESTree.Node {
  const values = [value];
  let given = value;
  for (const node of values) {
    given = node;
    const isFlattened = node.type === AST_NODE_TYPES.CallExpression && callName(node) === 'flatMap';
    const source = isFlattened ? undefined : sameSizeSource(node);
    if (source !== undefined && values.length < MAX_PARTS) {
      values.push(source);
    }
  }
  return given;
}

function keepsSize({ name, call }: Step): boolean {
  const [callback] = call.arguments;
  if (name !== TRANSFORM || !isFunctionNode(callback)) {
    return false;
  }
  const [parameter] = callback.params;
  const returned = unwrapped(soleReturnedValue(callback));
  const given = nameOf(parameter);
  return returned !== undefined && given !== undefined && nameOf(givenList(returned)) === given;
}

function schemaSteps(scope: ChainScope, schema: TSESTree.Node): readonly Step[] {
  const parts = [schema];
  const groups: (readonly Step[])[] = [];
  for (const part of parts) {
    const { root, steps: own } = chainSteps(resolveConstant(scope.context, part));
    groups.push(own);
    if (isZod(scope, root)) {
      const steps = groups.toReversed().flat();
      return steps.some((step) => NEW_VALUE_STEPS.has(step.name) && !keepsSize(step)) ? [] : steps;
    }
    if (root?.type === AST_NODE_TYPES.Identifier && parts.length < MAX_PARTS) {
      parts.push(root);
    }
  }
  return [];
}

function fieldSchema(scope: ChainScope, schema: TSESTree.Node, name: string): MaybeNode {
  return schemaSteps(scope, schema)
    .filter((step) => OBJECT_STEPS.has(step.name))
    .map((step) => ownField(resolveConstant(scope.context, step.call.arguments[0]), name))
    .findLast((field) => field !== undefined);
}

function isLimitedSchema(scope: ChainScope, schema: TSESTree.Node): boolean {
  const steps = schemaSteps(scope, schema);
  const made = steps.findLastIndex((step) => step.name === ARRAY);
  return made !== -1 && steps.slice(made + 1).some((step) => LIMIT_STEPS.has(step.name));
}

function parsedPath(parser: string | undefined, path: readonly string[]) {
  if (PARSERS.has(parser)) {
    return path;
  }
  return SAFE_PARSERS.has(parser) && path[0] === 'data' ? path.slice(1) : undefined;
}

/** Whether `call` parses a value with a zod schema that limits the size of the array under `path`. */
export function parsesLimitedList(
  scope: ChainScope,
  call: TSESTree.CallExpression,
  path: readonly string[],
): boolean {
  const step = chainSteps(call).steps.at(-1);
  const fields = parsedPath(step?.name, path);
  if (step === undefined || fields === undefined) {
    return false;
  }
  const schema = fields.reduce<MaybeNode>(
    (current, name) => (current === undefined ? undefined : fieldSchema(scope, current, name)),
    step.object,
  );
  return schema !== undefined && isLimitedSchema(scope, schema);
}
