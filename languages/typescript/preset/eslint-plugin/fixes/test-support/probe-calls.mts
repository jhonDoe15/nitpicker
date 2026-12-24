import path from 'node:path';
import * as typescriptParser from '@typescript-eslint/parser';
import { TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../rules/security/security-values.mts';

type Probe<Result> = (context: Context, node: TSESTree.Node) => Result;

type Source = {
  readonly code: string;
  readonly selector: string;
  readonly filename?: string;
  readonly sourceType?: 'module' | 'script';
};

export function probed<Result>(
  { code, selector, filename = 'probe.ts', sourceType = 'module' }: Source,
  probe: Probe<Result>,
): Result[] {
  const results: Result[] = [];
  const run: TSESLint.RuleModule<string> = {
    meta: { type: 'problem', messages: {}, schema: [] },
    defaultOptions: [],
    create: (context) => ({
      [selector]: (node: TSESTree.Node) => {
        results.push(probe(context, node));
      },
    }),
  };
  const linter = new TSESLint.Linter({
    configType: 'flat',
    cwd: path.parse(path.resolve(filename)).root,
  });
  const config: TSESLint.FlatConfig.Config = {
    files: ['**/*.ts', '**/*.cts'],
    plugins: { probe: { rules: { run } } },
    languageOptions: { parser: typescriptParser, sourceType, ecmaVersion: 'latest' },
    rules: { 'probe/run': 'error' },
  };
  const messages = linter.verify(code, config, { filename });
  if (messages.length > 0) {
    throw new Error(messages.map((message) => message.message).join('\n'));
  }
  return results;
}
