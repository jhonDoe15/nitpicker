import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import * as parser from '@typescript-eslint/parser';
import type { FixPlans } from '../../edits/plans.mts';
import type { FixPlan } from '../ranges.mts';

export type ProbeContext = Readonly<TSESLint.RuleContext<'probe', []>>;

export type ProbeSource = {
  readonly code: string;
  readonly filename?: string | undefined;
  readonly root?: string | undefined;
  readonly ecmaVersion?: TSESLint.FlatConfig.EcmaVersion;
};

function languageOptions({
  root,
  ecmaVersion = 'latest',
}: ProbeSource): TSESLint.FlatConfig.LanguageOptions {
  const parserOptions =
    root === undefined
      ? {}
      : {
          project: './tsconfig.json',
          tsconfigRootDir: root,
          disallowAutomaticSingleRunInference: true,
        };
  return { parser, sourceType: 'module', ecmaVersion, parserOptions };
}

function linted(
  source: ProbeSource,
  selector: string,
  visit: (node: TSESTree.Node, context: ProbeContext) => void,
): TSESLint.Linter.LintMessage[] {
  const rule: TSESLint.RuleModule<'probe'> = {
    meta: {
      type: 'problem',
      fixable: 'code',
      schema: [],
      messages: { probe: 'probe' },
      defaultOptions: [],
    },
    create: (context) => ({
      [selector]: (node: TSESTree.Node) => {
        visit(node, context);
      },
    }),
  };
  const linter = new TSESLint.Linter({
    configType: 'flat',
    ...(source.root === undefined ? {} : { cwd: source.root }),
  });
  const messages = linter.verify(
    source.code,
    [
      {
        files: ['**/*.ts'],
        languageOptions: languageOptions(source),
        plugins: { probe: { rules: { run: rule } } },
        rules: { 'probe/run': 'error' },
      },
    ],
    { filename: source.filename ?? 'probe.ts' },
  );
  const failed = messages.find(({ ruleId }) => ruleId === null);
  if (failed !== undefined) {
    throw new TypeError(failed.message);
  }
  return messages;
}

export function probed<Value>(
  source: ProbeSource | string,
  selector: string,
  read: (node: TSESTree.Node, context: ProbeContext) => Value,
): Value[] {
  const values: Value[] = [];
  linted(typeof source === 'string' ? { code: source } : source, selector, (node, context) => {
    values.push(read(node, context));
  });
  return values;
}

export function fixedBy(
  source: ProbeSource | string,
  selector: string,
  plan: (node: TSESTree.Node, context: ProbeContext) => FixPlan | FixPlans | undefined,
): string | undefined {
  const given = typeof source === 'string' ? { code: source } : source;
  const [message] = linted(given, selector, (node, context) => {
    const fix = plan(node, context);
    if (fix !== undefined) {
      context.report({ node, messageId: 'probe', fix });
    }
  });
  const fix = message?.fix;
  return fix === undefined
    ? undefined
    : `${given.code.slice(0, fix.range[0])}${fix.text}${given.code.slice(fix.range[1])}`;
}

export function callOf(node: TSESTree.Node): TSESTree.CallExpression {
  if (node.type !== AST_NODE_TYPES.CallExpression) {
    throw new TypeError('Expected a call expression.');
  }
  return node;
}

export function argumentOf(node: TSESTree.Node, index: number): TSESTree.Node {
  const argument = callOf(node).arguments[index];
  if (argument === undefined) {
    throw new TypeError(`The call has no argument ${String(index)}.`);
  }
  return argument;
}

export function propertyOf(node: TSESTree.Node, index: number): TSESTree.ObjectLiteralElement {
  if (node.type !== AST_NODE_TYPES.ObjectExpression || node.properties[index] === undefined) {
    throw new TypeError(`Expected an object with a property ${String(index)}.`);
  }
  return node.properties[index];
}
