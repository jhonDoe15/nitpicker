import type { TSESLint, TSESTree } from '@typescript-eslint/utils';
import { Linter, type Rule } from 'eslint';
import * as parser from '@typescript-eslint/parser';
import { isNode } from '../../rules/typed/node-views.mts';
import { typedSourceCode } from '../linted-program.mts';

export type Probe = { readonly sourceCode: Readonly<TSESLint.SourceCode>; readonly code: string };

export function probed<Value>(
  code: string,
  selector: string,
  read: (node: TSESTree.Node, probe: Probe) => Value,
): Value[] {
  const found: Value[] = [];
  const grab: Rule.RuleModule = {
    create: (context) => ({
      [selector]: (node: unknown) => {
        if (isNode(node)) {
          found.push(read(node, { sourceCode: typedSourceCode(context.sourceCode), code }));
        }
      },
    }),
  };
  const messages = new Linter().verify(
    code,
    {
      files: ['**/*.ts'],
      languageOptions: { parser },
      plugins: { probe: { rules: { grab } } },
      rules: { 'probe/grab': 'error' },
    },
    'probe.ts',
  );
  const [first] = messages;
  if (first !== undefined) {
    throw new TypeError(first.message);
  }
  return found;
}
