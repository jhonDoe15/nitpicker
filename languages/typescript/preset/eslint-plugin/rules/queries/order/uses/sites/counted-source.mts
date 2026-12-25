import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { callName, type Context } from '../../../../security/security-values.mts';
import { chainSteps, outermostCall, type Step } from '../../../query-chains.mts';

const SOURCE_STEPS = new Set<string | undefined>(['from', 'selectFrom']);
const SELECT = 'select';
const COUNTING_STEPS = new Set<string | undefined>([
  ...SOURCE_STEPS,
  SELECT,
  'execute',
  'executeTakeFirst',
  'executeTakeFirstOrThrow',
  'then',
]);
const ROW_COUNTS = [
  /^(?:[^=]*=>\s*)?(?:[\w.()]+\.)?(?:count|countAll(?:<[^>]*>)?)\(\s*\)(?:\.(?:as|mapWith)\([^()]*\))*$/iu,
  /^(?:[^=]*=>\s*)?(?:[\w.()]+\.)?sql(?:<[^>]*>)?`\s*count\(\s*\*\s*\)(?:::\w+)?\s*`(?:\.(?:as|mapWith)\([^()]*\))*$/iu,
];

function selected(argument: TSESTree.Node): readonly TSESTree.Node[] {
  return argument.type === AST_NODE_TYPES.ObjectExpression
    ? argument.properties.map((property) =>
        property.type === AST_NODE_TYPES.Property ? property.value : property,
      )
    : [argument];
}

function countsRows(context: Context, steps: readonly Step[]): boolean {
  const selections = steps
    .filter(({ name }) => name === SELECT)
    .flatMap(({ call }) => call.arguments.flatMap(selected));
  const texts = selections.map((node) => context.sourceCode.getText(node));
  return (
    texts.length > 0 && texts.every((text) => ROW_COUNTS.some((pattern) => pattern.test(text)))
  );
}

export function isCountedSource(context: Context, site: TSESTree.Node): boolean {
  const { parent } = site;
  if (
    parent?.type !== AST_NODE_TYPES.CallExpression ||
    parent.arguments[0] !== site ||
    !SOURCE_STEPS.has(callName(parent))
  ) {
    return false;
  }
  const { steps } = chainSteps(outermostCall(parent));
  return steps.every(({ name }) => COUNTING_STEPS.has(name)) && countsRows(context, steps);
}
