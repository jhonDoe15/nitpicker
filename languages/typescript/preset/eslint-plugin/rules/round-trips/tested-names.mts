import { appendAll, lastOf } from '../../../../../../shared/lists/lists.mts';
import { readdirSync, readFileSync, realpathSync, statSync, type Dirent } from 'node:fs';
import path from 'node:path';
import type TypeScript from 'typescript';
import { ts } from '../typed/typescript-views.mts';
import { readStamped } from '../../../modules/stamped-file-cache.mts';
import { scriptKindOf } from '../../../modules/module-sources.mts';
import { EXCLUDED_PATH_PATTERN, toPosix } from '../../../layout.mts';
import {
  hasRepositoryMarker,
  walkedPaths,
} from '../../../../../../shared/project-files/tree-walk.mts';
import { projectFilePaths } from '../../../../../../shared/project-files/project-files.mts';
import { readOnce } from '../../../../../../shared/values/caching/frozen-reads.mts';
import { once } from '../../../../../../shared/values/caching/memoized.mts';
import { readLayout } from '../../../head-policy.mts';
import { attempt } from '../../../../../../shared/values/attempt/attempt.mts';
import { containedPath } from '../../../../../../shared/paths/contained-path.mts';

type Scan = {
  readonly tests: Set<string>[];
  readonly helpers: (readonly [string, Set<string>])[];
};
type Named = { readonly name: string };
type NamedPair = { readonly earlier: Named; readonly later: Named };
type TestSource = {
  readonly mentions: (names: ReadonlySet<string>) => boolean;
  readonly scan: () => Scan;
};

const TEST_CALLS = new Set(['it', 'test', 'specify']);
const WORDS = /[\p{ID_Continue}$]+/gu;
const EXCLUDED = new RegExp(EXCLUDED_PATH_PATTERN, 'u');
const files = new Map<string, { readonly stamp: string; readonly value: TestSource }>();

function calleeOf(node: TypeScript.Node): TypeScript.Node | undefined {
  if (ts.isCallExpression(node) || ts.isPropertyAccessExpression(node)) {
    return node.expression;
  }
  return ts.isTaggedTemplateExpression(node) ? node.tag : undefined;
}

function rootName(expression: TypeScript.Node): string | undefined {
  const chain = [expression];
  for (const current of chain) {
    const inner = calleeOf(current);
    if (inner !== undefined) {
      chain.push(inner);
    }
  }
  const root = lastOf(chain, expression);
  return ts.isIdentifier(root) ? root.text : undefined;
}

function namesIn(nodes: readonly TypeScript.Node[]): Set<string> {
  const names = new Set<string>();
  function visit(child: TypeScript.Node): void {
    if (ts.isIdentifier(child)) {
      names.add(child.text);
    }
    ts.forEachChild(child, visit);
  }
  for (const node of nodes) {
    visit(node);
  }
  return names;
}

function isFunction(
  node: TypeScript.Node | undefined,
): node is TypeScript.ArrowFunction | TypeScript.FunctionExpression {
  return node !== undefined && (ts.isArrowFunction(node) || ts.isFunctionExpression(node));
}

function helperOf(node: TypeScript.Node): (readonly [string, Set<string>])[] {
  if (ts.isFunctionDeclaration(node) && node.name !== undefined) {
    return [[node.name.text, namesIn([node])]];
  }
  if (
    ts.isVariableDeclaration(node) &&
    ts.isIdentifier(node.name) &&
    isFunction(node.initializer)
  ) {
    return [[node.name.text, namesIn([node.initializer])]];
  }
  return [];
}

function isTestCall(node: TypeScript.Node): node is TypeScript.CallExpression {
  const root = ts.isCallExpression(node) ? rootName(node.expression) : undefined;
  return root !== undefined && TEST_CALLS.has(root);
}

function scanned(file: string, text: string): Scan {
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, scriptKindOf(file));
  const tests: Set<string>[] = [];
  const helpers: (readonly [string, Set<string>])[] = [];
  function visit(node: TypeScript.Node): void {
    if (isTestCall(node)) {
      tests.push(namesIn(node.arguments.slice(1)));
    }
    appendAll(helpers, helperOf(node));
    ts.forEachChild(node, visit);
  }
  visit(source);
  return { tests, helpers };
}

function testSource(file: string): TestSource {
  const text = readFileSync(file, 'utf8');
  const words = once(() => new Set(text.match(WORDS)));
  return {
    mentions: (names) => [...names].some((name) => text.includes(name) && words().has(name)),
    scan: once(() => scanned(file, text)),
  };
}

function isSkipped(projectRoot: string, absolute: string, entry: Named): boolean {
  return entry.name.startsWith('.') || EXCLUDED.test(toPosix(path.relative(projectRoot, absolute)));
}

function walkedUnder(projectRoot: string, root: string, prefix: string): string[] {
  return walkedPaths(root, {
    skipDirectory: (absolute, entry) =>
      isSkipped(projectRoot, path.join(projectRoot, prefix, path.relative(root, absolute)), entry),
    includeLinks: undefined,
  }).map((file) => (prefix === '' ? file : `${prefix}/${file}`));
}

function linkedDirectory(projectRoot: string, entry: Dirent): string | undefined {
  if (
    !entry.isSymbolicLink() ||
    isSkipped(projectRoot, path.join(projectRoot, entry.name), entry)
  ) {
    return undefined;
  }
  const target = attempt(() =>
    realpathSync(
      containedPath(path.resolve(projectRoot), entry.name, {
        outside: (name: string) => `${name} is not inside the project`,
      }),
    ),
  );
  if (!target.ok) {
    return undefined;
  }
  const directory = attempt(() => statSync(target.value).isDirectory());
  return directory.ok && directory.value ? target.value : undefined;
}

function projectFiles(projectRoot: string): string[] {
  const linked = readdirSync(projectRoot, { withFileTypes: true }).flatMap((entry) => {
    const target = linkedDirectory(projectRoot, entry);
    return target === undefined ? [] : walkedUnder(projectRoot, target, entry.name);
  });
  return [...walkedUnder(projectRoot, projectRoot, ''), ...linked];
}

function listedFiles(projectRoot: string): string[] {
  return projectFilePaths(projectRoot, {
    skipDirectory: (absolute, entry) =>
      isSkipped(projectRoot, absolute, entry) || hasRepositoryMarker(absolute),
  });
}

function shares(left: ReadonlySet<string>, right: ReadonlySet<string>): boolean {
  const [few, many] = left.size < right.size ? [left, right] : [right, left];
  for (const name of few) {
    if (many.has(name)) {
      return true;
    }
  }
  return false;
}

function withCallers(sources: readonly TestSource[], reaching: ReadonlySet<string>): Set<string> {
  const callers = sources
    .filter(({ mentions }) => mentions(reaching))
    .flatMap(({ scan }) => scan().helpers)
    .filter(([, names]) => shares(names, reaching));
  return new Set([...reaching, ...callers.map(([helper]) => helper)]);
}

function hasTestOfBoth(
  sources: readonly TestSource[],
  first: ReadonlySet<string>,
  second: ReadonlySet<string>,
): boolean {
  return sources
    .filter(({ mentions }) => mentions(first) && mentions(second))
    .some(({ scan }) =>
      scan().tests.some((names) => shares(names, first) && shares(names, second)),
    );
}

function isTestedThroughHelpers(sources: readonly TestSource[], pair: NamedPair): boolean {
  const reached = [[new Set([pair.earlier.name]), new Set([pair.later.name])] as const];
  for (const [first, second] of reached) {
    if (hasTestOfBoth(sources, first, second)) {
      return true;
    }
    const callingFirst = withCallers(sources, first);
    const callingSecond = withCallers(sources, second);
    if (callingFirst.size + callingSecond.size > first.size + second.size) {
      reached.push([callingFirst, callingSecond]);
    }
  }
  return false;
}

function testSourcesIn(
  filesOf: (projectRoot: string) => string[],
): (projectRoot: string) => readonly TestSource[] {
  return readOnce((projectRoot: string) => {
    const layout = readLayout();
    return filesOf(projectRoot)
      .filter(
        (file) =>
          layout.isTestFile(file) && !layout.isExcluded(file) && !layout.isGeneratedPath(file),
      )
      .map((file) => readStamped(files, path.join(projectRoot, file), testSource))
      .filter((source) => source !== undefined);
  });
}

const listedTestSources = testSourcesIn(listedFiles);
const allTestSources = testSourcesIn(projectFiles);

/** The pairs no test names together. The disk, ignored files included, is only walked for a pair no listed test has. */
export function untestedPairs<Pair extends NamedPair>(
  projectRoot: string,
  pairs: readonly Pair[],
): Pair[] {
  return [listedTestSources, allTestSources].reduce<Pair[]>(
    (left, sourcesIn) =>
      left.filter((pair) => !isTestedThroughHelpers(sourcesIn(projectRoot), pair)),
    [...pairs],
  );
}
