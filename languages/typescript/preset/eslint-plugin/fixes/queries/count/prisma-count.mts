import type { TSESTree } from '@typescript-eslint/utils';
import { calleeFamily, PRISMA } from '../../../rules/queries/receivers/orm-callee.mts';
import { memberName, type Context } from '../../../rules/security/security-values.mts';
import type { TextEdit } from '../../edits/text.mts';
import { memberCallee } from '../../support/calls.mts';
import { isPlainObject, keyName } from '../../support/objects.mts';
import { projectMentions } from '../../support/project/program.mts';

const WHERE = 'where';
const HOOKS = ['$use(', '$extends('];
const DROPPED = new Set(['orderBy', 'select', 'include', 'omit', 'relationLoadStrategy']);

function optionEdits(
  context: Context,
  options: TSESTree.CallExpressionArgument,
): TextEdit[] | undefined {
  if (!isPlainObject(options)) {
    return undefined;
  }
  const keys = options.properties.map((property) => keyName(property));
  if (!keys.every((key) => key !== undefined && (key === WHERE || DROPPED.has(key)))) {
    return undefined;
  }
  if (keys.every((key) => key === WHERE)) {
    return [];
  }
  const where = options.properties.find((property) => keyName(property) === WHERE);
  const text = where === undefined ? '' : `{ ${context.sourceCode.getText(where)} }`;
  return [{ range: options.range, text }];
}

function isPlainFindMany(
  context: Context,
  call: TSESTree.CallExpression,
  callee: TSESTree.MemberExpression,
): boolean {
  return (
    memberName(callee) === 'findMany' &&
    call.arguments.length <= 1 &&
    calleeFamily(context, call) === PRISMA &&
    !projectMentions(context, HOOKS)
  );
}

export function prismaCountEdits(
  context: Context,
  call: TSESTree.CallExpression,
): TextEdit[] | undefined {
  const callee = memberCallee(call);
  if (callee === undefined || !isPlainFindMany(context, call, callee)) {
    return undefined;
  }
  const [options] = call.arguments;
  const rest = options === undefined ? [] : optionEdits(context, options);
  return rest === undefined
    ? undefined
    : [{ range: callee.property.range, text: 'count' }, ...rest];
}
