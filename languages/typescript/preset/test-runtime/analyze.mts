import { isTestsAsAWhole } from '../layout/source-root/root-paths.mts';
import type TypeScript from 'typescript';
import { typescriptApi } from '../../adapters/typed/typescript-program.mts';
import type {
  AnalysisLayout,
  AnalyzeOptions,
  Edge,
  Graph,
  GraphDependency,
  GraphModule,
  RuntimeReport,
  WorkspaceImport,
} from './analysis-types.mts';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { classifier, isTypeOnlyDependency, reporter } from './analysis-views.mts';
import { containedPath } from '../../../../core/fix/tool-steps/paths/contained-path.mts';
import { defaultResolvedLayout } from '../layout.mts';
import { depthFirst } from '../../../../shared/traversal.mts';
import { escapeRegExp } from '../../../../shared/paths/glob.mts';
import { isExcludedPath, normalizePath } from '../dependency-graph/cruise.mts';
import { memoized } from '../../../../shared/values/caching/memoized.mts';
import { syntaxChildren } from '../syntax/children.mts';
import { calledSpecifiers } from './workspace-sources/written-specifiers.mts';
import { workspaceImportsIn, workspaceSourceIn } from './workspace-sources/workspace-sources.mts';

function dynamicImportSpecifier(node: TypeScript.Node): string | undefined {
  const ts = typescriptApi();
  if (!(
    ts.isCallExpression(node) &&
    node.expression.kind === ts.SyntaxKind.ImportKeyword &&
    node.arguments.length === 1
  )) {
    return undefined;
  }
  const [argument] = node.arguments;
  return argument !== undefined && ts.isStringLiteral(argument) ? argument.text : undefined;
}

function mayAddEvidence(sourceText: string, specifiers: readonly string[]): boolean {
  if (specifiers.length === 0) {
    return false;
  }
  const written = calledSpecifiers(sourceText);
  return written === undefined || specifiers.some((specifier) => written.has(specifier));
}

function dynamicImportsOf(
  source: string,
  sourceText: string,
  staticSpecifiers: readonly string[],
): ReadonlySet<string> {
  const dynamicImports = new Set<string>();
  if (!mayAddEvidence(sourceText, staticSpecifiers)) {
    return dynamicImports;
  }
  const ts = typescriptApi();
  const sourceFile = ts.createSourceFile(source, sourceText, ts.ScriptTarget.Latest, true);

  for (const node of depthFirst<TypeScript.Node>(sourceFile, syntaxChildren)) {
    const specifier = dynamicImportSpecifier(node);
    if (specifier !== undefined) {
      dynamicImports.add(specifier);
    }
  }
  return dynamicImports;
}

function isPathExcludedTest(source: string, layout: AnalysisLayout): boolean {
  return (
    isTestsAsAWhole(layout) ||
    isExcludedPath(source) ||
    layout.isExcluded(source) ||
    layout.isEndToEndTest(source) ||
    new RegExp(`(?:^|/)(?:${layout.testRoots.map(escapeRegExp).join('|')})/contract(?:/|$)`).test(
      source,
    )
  );
}

function isProduction(
  source: string,
  productionRoots: readonly string[],
  layout: AnalysisLayout,
): boolean {
  return productionRoots.some((root) => layout.isSourceUnderRoot(source, root));
}

function isDynamicDependency(dependency: GraphDependency): boolean {
  return (
    dependency.dynamic === true ||
    dependency.dependencyTypes?.some((kind) => kind.includes('dynamic')) === true
  );
}

function addImportEdges(
  known: Edge[],
  imports: readonly WorkspaceImport[],
  targets: Set<string>,
): void {
  for (const { specifier, target, runtime } of imports) {
    if (!known.some((edge) => edge.specifier === specifier)) {
      const resolved = normalizePath(target);
      targets.add(resolved);
      known.push({ target: resolved, kind: runtime ? 'runtime' : 'type-only', dynamic: false });
    }
  }
}

function addWorkspaceEdges(
  edges: Map<string, Edge[]>,
  imports: (source: string) => readonly WorkspaceImport[],
  isProductionModule: (source: string) => boolean,
): Set<string> {
  const targets = new Set<string>();
  for (const [source, known] of edges) {
    if (!isProductionModule(source)) {
      addImportEdges(known, imports(source), targets);
    }
  }
  return targets;
}

function workspaceOf(
  projectRoot: string | undefined,
  sourceTexts: ReadonlyMap<string, string>,
): {
  readonly isWorkspaceSource: (source: string) => boolean;
  readonly imports: (source: string) => readonly WorkspaceImport[];
} {
  return projectRoot === undefined
    ? { isWorkspaceSource: () => false, imports: () => [] }
    : {
        isWorkspaceSource: workspaceSourceIn(projectRoot),
        imports: workspaceImportsIn(projectRoot, sourceTexts),
      };
}

function importEdges(source: string, module: GraphModule, sourceText: string): Edge[] {
  const resolved = (module.dependencies ?? []).filter(
    (dependency) => typeof dependency.resolved === 'string',
  );
  const staticSpecifiers = resolved
    .filter((dependency) => !isDynamicDependency(dependency))
    .map((dependency) => dependency.module ?? '');
  const dynamicImports = dynamicImportsOf(source, sourceText, staticSpecifiers);
  return resolved.map((dependency): Edge => {
    const dynamic = isDynamicDependency(dependency) || dynamicImports.has(dependency.module ?? '');
    return {
      target: normalizePath(String(dependency.resolved)),
      kind: !dynamic && isTypeOnlyDependency(dependency) ? 'type-only' : 'runtime',
      dynamic,
      specifier: dependency.couldNotResolve === true ? undefined : dependency.module,
    };
  });
}

function dependencyMap(
  modules: readonly GraphModule[],
  sourceTexts: ReadonlyMap<string, string>,
): Map<string, Edge[]> {
  const moduleSet = new Set(modules.map((module) => normalizePath(module.source)));
  return new Map(
    modules.map((module): [string, Edge[]] => {
      const source = normalizePath(module.source);
      return [
        source,
        importEdges(source, module, sourceTexts.get(source) ?? '').filter(
          ({ target }) => moduleSet.has(target) && !isExcludedPath(target),
        ),
      ];
    }),
  );
}

function referencedBridges(
  runtimeModules: ReadonlySet<string>,
  sourceText: string,
  bridges: readonly string[],
): string[] {
  return bridges.filter((bridge) => {
    if (runtimeModules.has(bridge)) {
      return true;
    }
    const basename = path.posix.basename(bridge);
    return sourceText.includes(basename);
  });
}

function isModuleList(value: unknown): value is readonly GraphModule[] {
  return Array.isArray(value);
}

function modulesOf(graph: Graph | undefined): readonly GraphModule[] {
  const modules = graph?.modules;
  if (!isModuleList(modules)) {
    throw new TypeError('Expected a dependency-cruiser graph with a modules array');
  }
  return modules;
}

export async function loadModuleSources(
  graph: Graph | undefined,
  rootDirectory: string,
  layout: AnalysisLayout = defaultResolvedLayout,
): Promise<Map<string, string>> {
  const entries = await Promise.all(
    modulesOf(graph)
      .map((module) => normalizePath(module.source))
      .filter((source) => layout.isRunnerTestFile(source) && !isExcludedPath(source))
      .map(async (source): Promise<[string, string]> => [
        source,
        await readFile(containedPath(rootDirectory, source), 'utf8'),
      ]),
  );
  return new Map(entries);
}

function defaultBridges(layout: AnalysisLayout): string[] {
  return layout.testRoots.flatMap((root) =>
    layout.entryExtensions.map((extension) => `${root}/fixtures/app-process.${extension}`),
  );
}

export function analyzeTestRuntime(
  graph: Graph | undefined,
  {
    layout = defaultResolvedLayout,
    productionRoots = [layout.sourceRoot],
    projectRoot,
    sourceTexts = new Map<string, string>(),
    subprocessBridges = defaultBridges(layout),
  }: AnalyzeOptions = {},
): RuntimeReport {
  const modules = modulesOf(graph);

  const context = {
    layout,
    dependencies: dependencyMap(modules, sourceTexts),
    sourceTexts,
    bridges: subprocessBridges.map(normalizePath),
    productionRoots: productionRoots.map((root) => normalizePath(root).replace(/\/$/, '')),
  };
  const allTests = modules
    .map((module) => normalizePath(module.source))
    .filter((source) => layout.isRunnerTestFile(source))
    .sort();
  const workspace = workspaceOf(projectRoot, sourceTexts);
  const isOwnOrSiblingSource = memoized(
    (source: string) =>
      isProduction(source, context.productionRoots, layout) || workspace.isWorkspaceSource(source),
  );
  const packageTargets = addWorkspaceEdges(
    context.dependencies,
    workspace.imports,
    isOwnOrSiblingSource,
  );
  function isProductionModule(source: string): boolean {
    return packageTargets.has(source) || isOwnOrSiblingSource(source);
  }
  return reporter.report({
    tests: allTests.filter((source) => !isPathExcludedTest(source, layout)),
    excluded: allTests.filter((source) => isPathExcludedTest(source, layout)),
    classify: (source) =>
      classifier.classify(source, {
        edges: context.dependencies,
        isProduction: isProductionModule,
        bridgesOf: (test, visited) =>
          referencedBridges(visited, context.sourceTexts.get(test) ?? '', context.bridges),
      }),
  });
}
