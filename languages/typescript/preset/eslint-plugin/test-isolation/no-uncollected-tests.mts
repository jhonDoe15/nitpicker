import { existsSync } from 'node:fs';
import path from 'node:path';
import { AST_NODE_TYPES, type TSESLint } from '@typescript-eslint/utils';
import { moduleReferencesOf } from '../../modules/module-sources.mts';
import { resolveModuleSpecifier } from '../../modules/module-resolution.mts';
import { perLayout } from '../rules/typed/policy-views.mts';
import { isTestFunctionChain } from '../test-quality/test-calls.mts';
import {
  RUNNER_OPTION_SCHEMA,
  isCollectedByRunner,
  runnerOf,
  vocabularyOf,
} from '../rules/runner-apis/runner-option.mts';
import { folderRelativePaths, isCollectedByNestedRunner } from './collected-elsewhere.mts';

const TYPE_TEST_NAME = /\.(?:test|spec)-d\.[cm]?[jt]sx?$/u;

type CollectionContext = Parameters<typeof isCollectedByRunner>[0];

function collectedByRunner(context: CollectionContext): boolean {
  return (
    isCollectedByRunner(context, folderRelativePaths(context.filename)) ||
    isCollectedByNestedRunner(context.filename, context.cwd)
  );
}

// Scan once per project and runner, only when a real file misses the runner patterns.
const importedTests = perLayout((layout) => {
  const cache = new Map<string, ReadonlySet<string>>();
  return (context: CollectionContext): ReadonlySet<string> => {
    const key = JSON.stringify([context.cwd, runnerOf(context)]);
    const cached = cache.get(key);
    if (cached !== undefined) {
      return cached;
    }
    const files = layout
      .projectCodeFiles(context.cwd)
      .map((file) => path.resolve(context.cwd, file));
    const { cwd, options } = context;
    const entries = files.filter((filename) => collectedByRunner({ cwd, options, filename }));
    const reached = runtimeImports(entries, new Set(files));
    cache.set(key, reached);
    return reached;
  };
});

function runtimeImports(entries: string[], files: ReadonlySet<string>): ReadonlySet<string> {
  const reached = new Set(entries);
  for (const file of reached) {
    for (const { source, runtime } of moduleReferencesOf(file)) {
      if (runtime) {
        const target = resolveModuleSpecifier(source, file).path;
        if (target !== undefined && files.has(path.normalize(target))) {
          reached.add(path.normalize(target));
        }
      }
    }
  }
  return reached;
}

export function isCollected(context: CollectionContext): boolean {
  return (
    collectedByRunner(context) ||
    (runnerOf(context) === 'vitest' && TYPE_TEST_NAME.test(context.filename)) ||
    (existsSync(context.filename) && importedTests()(context).has(path.resolve(context.filename)))
  );
}

export const rule: TSESLint.RuleModule<'neverRuns'> = {
  meta: {
    type: 'problem',
    docs: { description: 'Report test calls in a file the test runner never collects' },
    schema: RUNNER_OPTION_SCHEMA,
    messages: {
      neverRuns:
        'This file defines tests but the test runner does not collect it, so they never run. {{collectIt}} An exception fits only when another test file runs it on purpose.',
    },
  },
  create(context) {
    return {
      Program(program) {
        const [first] = program.body.filter(
          (statement) =>
            statement.type === AST_NODE_TYPES.ExpressionStatement &&
            statement.expression.type === AST_NODE_TYPES.CallExpression &&
            isTestFunctionChain(statement.expression.callee),
        );
        if (first !== undefined && !isCollected(context)) {
          context.report({
            node: first,
            messageId: 'neverRuns',
            data: { collectIt: vocabularyOf(context).collectIt },
          });
        }
      },
    };
  },
};
