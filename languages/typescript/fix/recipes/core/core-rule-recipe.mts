import { createRequire } from 'node:module';
import { TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { isNode } from '../../../preset/eslint-plugin/rules/typed/node-views.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import {
  recipeFields,
  type CoreFacts,
  type FileRecipe,
  type Fix,
  type Planned,
} from './core-recipe-facts.mts';
import { SCRIPT_FILE } from '../../../../../shared/patterns/file-patterns.mts';

type CoreEdit = { readonly start: number; readonly end: number; readonly text: string };
export type CorePlan = { readonly edits: readonly CoreEdit[] } | { readonly declined: string };
type SourceCode = TSESLint.SourceCode;

export type CoreRequest = {
  readonly name: string;
  readonly text: string;
  readonly sourceCode: SourceCode;
  readonly node: TSESTree.Node;
  readonly range: { readonly start: number; readonly end: number };
};

type CodeFile = { readonly path: string; readonly text: string };
type CoreRecipe = CoreFacts & { readonly plan: (request: CoreRequest) => CorePlan };

const require = createRequire(import.meta.url);

type Parser = TSESLint.Parser.LooseParserModule;

function isParser(value: unknown): value is Parser {
  return typeof fieldOf(value, 'parseForESLint') === 'function';
}

function typescriptParser(): Parser {
  const parser = fieldOf(require('typescript-eslint'), 'parser');
  if (!isParser(parser)) {
    throw new TypeError('typescript-eslint has no parser');
  }
  return parser;
}

function lint(name: string, text: string, { rule, options }: CoreRecipe) {
  const linter = new TSESLint.Linter({ configType: 'flat' });
  const messages = linter.verify(
    text,
    [
      {
        files: ['**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}'],
        languageOptions: {
          parser: typescriptParser(),
          sourceType: 'module',
          ecmaVersion: 'latest',
          parserOptions: { ecmaFeatures: { jsx: name.endsWith('x') } },
        },
        linterOptions: { reportUnusedDisableDirectives: 'off' },
        rules: { [rule]: ['error', ...options] },
      },
    ],
    { filename: name },
  );
  return {
    messages: messages.filter(({ ruleId }) => ruleId === rule),
    sourceCode: linter.getSourceCode(),
  };
}

function coveringNode(
  sourceCode: SourceCode,
  start: number,
  end: number,
): TSESTree.Node | undefined {
  const first = sourceCode.getNodeByRangeIndex(start);
  const chain = isNode(first) ? [first] : [];
  for (const node of chain) {
    if (node.range[0] <= start && node.range[1] >= end) {
      return node;
    }
    if (node.parent !== undefined) {
      chain.push(node.parent);
    }
  }
  return undefined;
}

function offset(sourceCode: SourceCode, line: number, column: number): number {
  return sourceCode.getIndexFromLoc({ line, column: column - 1 });
}

function fileFixes(recipe: CoreRecipe, { path: name, text }: CodeFile): Planned {
  const { messages, sourceCode } = lint(name, text, recipe);
  const fixes: Fix[] = [];
  const notes: string[] = [];
  for (const message of messages) {
    const range =
      message.endLine === undefined || message.endColumn === undefined
        ? undefined
        : {
            start: offset(sourceCode, message.line, message.column),
            end: offset(sourceCode, message.endLine, message.endColumn),
          };
    const node = range === undefined ? undefined : coveringNode(sourceCode, range.start, range.end);
    const planned: CorePlan =
      node === undefined || range === undefined
        ? { declined: 'the reported code could not be parsed' }
        : recipe.plan({ name, text, sourceCode, node, range });
    if ('declined' in planned) {
      notes.push(
        `--fix left ${name}:${String(message.line)} eslint/${recipe.rule}: ${planned.declined}`,
      );
    } else {
      fixes.push({
        finding: { tool: 'eslint', rule: recipe.rule, path: name, line: message.line },
        edits: planned.edits.map((edit) => ({ type: 'replace', path: name, ...edit })),
      });
    }
  }
  return { fixes, notes };
}

export function coreRuleRecipe(
  facts: CoreFacts,
  planned: (request: CoreRequest) => CorePlan,
): FileRecipe {
  const recipe = { ...facts, plan: planned };
  return {
    ...recipeFields(facts),
    plan({ files, inputs }) {
      const planned = files
        .filter(
          ({ path: name }) =>
            SCRIPT_FILE.test(name) && inputs.isExcepted?.(recipe.rule, name) !== true,
        )
        .map((file) => fileFixes(recipe, file));
      return {
        fixes: planned.flatMap(({ fixes }) => fixes),
        notes: planned.flatMap(({ notes }) => notes),
      };
    },
  };
}
