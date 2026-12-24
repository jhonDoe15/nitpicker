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

function assignments(keys: ReadonlySet<string | undefined>): string[] {
  return HERMETIC_VALUES.filter(([key]) => !keys.has(key)).map(
    ([key, value]) => `${key}: ${value}`,
  );
}

function isProcessEnvSpread(
  sourceCode: SourceCode,
  property: TSESTree.ObjectLiteralElement,
): boolean {
  return (
    property.type === AST_NODE_TYPES.SpreadElement &&
    sourceCode.getText(property.argument) === 'process.env'
  );
}

function mayCarryGit(sourceCode: SourceCode, property: TSESTree.ObjectLiteralElement): boolean {
  return property.type === AST_NODE_TYPES.SpreadElement
    ? !isProcessEnvSpread(sourceCode, property)
    : keyName(property)?.startsWith('GIT_') === true;
}

function mergesEnv(options: TSESTree.ObjectExpression): boolean {
  const call = options.parent;
  return (
    call.type === AST_NODE_TYPES.CallExpression &&
    call.callee.type === AST_NODE_TYPES.Identifier &&
    call.callee.name.startsWith('execa')
  );
}

function afterSpread(
  sourceCode: SourceCode,
  { properties }: TSESTree.ObjectExpression,
  missing: string,
): FixPlan | undefined {
  const at = properties.findLastIndex((property) => isProcessEnvSpread(sourceCode, property));
  const spread = properties[at];
  const last = properties.at(-1);
  const earlier = properties.slice(0, at);
  if (
    spread === undefined ||
    last === undefined ||
    earlier.some((property) => mayCarryGit(sourceCode, property))
  ) {
    return undefined;
  }
  const after = sourceCode.text.slice(spread.range[1], last.range[1]);
  return replacing(
    [spread.range[1], last.range[1]],
    `, ${WITHOUT_INHERITED_GIT}${after}, ${missing}`,
  );
}

function beforeWritten(
  sourceCode: SourceCode,
  value: TSESTree.ObjectExpression,
  missing: string,
): FixPlan | undefined {
  const first = value.properties.at(0);
  const last = value.properties.at(-1);
  if (first === undefined || last === undefined) {
    return addingProperty(sourceCode, value, `${WITHOUT_INHERITED_GIT}, ${missing}`);
  }
  const written = sourceCode.text.slice(first.range[0], last.range[1]);
  return replacing(
    [first.range[0], last.range[1]],
    `${WITHOUT_INHERITED_GIT}, ${written}, ${missing}`,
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
  if (missing === '') {
    return undefined;
  }
  if (value.properties.some((property) => isProcessEnvSpread(sourceCode, property))) {
    return afterSpread(sourceCode, value, missing);
  }
  return mergesEnv(options)
    ? beforeWritten(sourceCode, value, missing)
    : addingProperty(sourceCode, value, missing);
}
