import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../rules/typed/node-views.mts';
import { addingProperty, isPlainObject, keyName } from '../support/objects.mts';
import { replacing, type FixPlan } from '../support/ranges.mts';

const HERMETIC_VALUES = [
  ['GIT_CONFIG_GLOBAL', "'/dev/null'"],
  ['GIT_CONFIG_NOSYSTEM', "'1'"],
] as const;

const WITHOUT_INHERITED_GIT =
  '...Object.fromEntries(Object.keys(process.env)' +
  ".filter((name) => name.startsWith('GIT_')).map((name) => [name, undefined]))";

function inheritedEnvironment(
  sourceCode: SourceCode,
  value: TSESTree.ObjectExpression,
): TSESTree.SpreadElement | undefined {
  return value.properties.findLast(
    (property): property is TSESTree.SpreadElement =>
      property.type === AST_NODE_TYPES.SpreadElement &&
      sourceCode.getText(property.argument) === 'process.env',
  );
}

function assignments(keys: ReadonlySet<string | undefined>): string[] {
  return HERMETIC_VALUES.filter(([key]) => !keys.has(key)).map(
    ([key, value]) => `${key}: ${value}`,
  );
}

export function hermeticFix(
  sourceCode: SourceCode,
  options: TSESTree.Node | undefined,
): FixPlan | undefined {
  if (!isPlainObject(options)) {
    return undefined;
  }
  const environment = options.properties.find(
    (property): property is TSESTree.Property =>
      property.type === AST_NODE_TYPES.Property && keyName(property) === 'env',
  );
  if (environment === undefined) {
    const text = ['...process.env', WITHOUT_INHERITED_GIT, ...assignments(new Set())].join(', ');
    return addingProperty(sourceCode, options, `env: { ${text} }`);
  }
  const value = environment.value;
  if (!isPlainObject(value, { allowSpread: true })) {
    return undefined;
  }
  const missing = assignments(new Set(value.properties.map(keyName))).join(', ');
  const spread = inheritedEnvironment(sourceCode, value);
  const last = value.properties.at(-1);
  if (missing === '' || spread === undefined || last === undefined) {
    return missing === '' ? undefined : addingProperty(sourceCode, value, missing);
  }
  const after = sourceCode.text.slice(spread.range[1], last.range[1]);
  return replacing(
    [spread.range[1], last.range[1]],
    `, ${WITHOUT_INHERITED_GIT}${after}, ${missing}`,
  );
}
