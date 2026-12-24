import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { Linter, type Rule } from 'eslint';
import * as parser from '@typescript-eslint/parser';
import { describe, expect, it } from 'vitest';
import { constantInitializer, outermostWrapper } from '../ancestry/ancestry.mts';
import { typedSourceCode } from '../../../test-support/linted-program.mts';

type Read = (node: TSESTree.Identifier, sourceCode: Readonly<TSESLint.SourceCode>) => string;

function isIdentifier(node: unknown): node is TSESTree.Identifier {
  return node instanceof Object && 'type' in node && node.type === AST_NODE_TYPES.Identifier;
}

function probed(code: string, selector: string, read: Read) {
  const found: string[] = [];
  const grab: Rule.RuleModule = {
    create: (context) => ({
      [selector]: (node: unknown) => {
        if (isIdentifier(node)) {
          found.push(read(node, typedSourceCode(context.sourceCode)));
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
  expect(messages).toEqual([]);
  return found;
}

describe('ancestry helpers', () => {
  it('climbs to the outermost wrapper and stays put under any other parent', () => {
    const wrappers = new Set(['TSAsExpression', 'TSNonNullExpression']);
    const code = 'const a = target! as string;\nconst b = [target];\nconst c = target;\n';

    expect(
      probed(code, 'Identifier[name="target"]', (node) => {
        const outer = outermostWrapper(node, wrappers);
        return `${outer.type}:${code.slice(...outer.range)}`;
      }),
    ).toEqual(['TSAsExpression:target! as string', 'Identifier:target', 'Identifier:target']);
  });

  it('resolves a constant to its initializer and nothing else to undefined', () => {
    const code = [
      'const one = 1;',
      'declare const two: number;',
      'let three = 3;',
      'one;',
      'two;',
      'three;',
      'missing;',
    ].join('\n');

    expect(
      probed(code, 'ExpressionStatement > Identifier', (node, sourceCode) => {
        const init = constantInitializer(sourceCode, node);
        return `${node.name}=${init === undefined ? 'none' : code.slice(...init.range)}`;
      }),
    ).toEqual(['one=1', 'two=none', 'three=none', 'missing=none']);
  });
});
