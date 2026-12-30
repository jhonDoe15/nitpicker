import type TypeScript from 'typescript';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { parentOf, typescriptApi } from '../../adapters/typed/typescript-program.mts';
import { parseDiagnosticsOf } from './typed/analysis-views.mts';
import { projectFilesUnder } from '../../../../shared/project-files/project-files.mts';
import { relativePath } from '../../../../shared/paths/contained-path.mts';
import { defaultResolvedLayout } from '../layout.mts';
import { depthFirst } from '../../../../shared/traversal.mts';
import { isExcludedPath, normalizePath } from '../dependency-graph/cruise.mts';
import { syntaxChildren } from '../syntax/children.mts';
import type { StructureLayout } from './typed/structure-types.mts';
import {
  curriedChain,
  functionUnits,
  isCurriedInner,
  isFunctionLike,
} from './units/function-units.mts';
import type { FunctionLike } from './units/function-unit-types.mts';
import { isListCallback, signatureFixes } from './units/callbacks.mts';
import { headerParts, isControlNode, isElseIf } from './sources/control-nodes.mts';
import { FUNCTION_STRUCTURE_LIMITS } from '../../../../shared/policy.mts';
import type {
  AnalysisClass,
  AnalysisFunction,
  FunctionMetrics,
  ProductionAnalysis,
  SourceAnalysis,
  UnparsedSource,
  WalkStep,
} from './typed/analysis-types.mts';
import { type Collected, productionAnalysis } from './units/production-summary.mts';
import { appendAll, largest } from '../../../../shared/lists/lists.mts';
import { blockingParseDiagnostics } from '../syntax/diagnostics/legacy-scripts.mts';
import { type EngineMetrics, engineMetrics } from './engine/engine-metrics.mts';
import { isUnanswered } from '../../../../shared/engine/notices/notice-scope.mts';
import type { Environment } from '../../../../shared/engine/engine-files.mts';

const ts = typescriptApi();
const NESTING_LIMIT = FUNCTION_STRUCTURE_LIMITS.maxControlNesting.limit;

function parseSource(source: string, filename: string): TypeScript.SourceFile {
  const sourceFile = ts.createSourceFile(filename, source, ts.ScriptTarget.Latest, true);
  const parseDiagnostics = blockingParseDiagnostics(filename, parseDiagnosticsOf(sourceFile));
  if (parseDiagnostics.length > 0) {
    const diagnostics = parseDiagnostics
      .map((diagnostic) => ts.flattenDiagnosticMessageText(diagnostic.messageText, '\n'))
      .join('; ');
    throw new SyntaxError(`Unable to parse ${filename}: ${diagnostics}`);
  }
  return sourceFile;
}

function location(
  sourceFile: TypeScript.SourceFile,
  node: TypeScript.Node,
): { start: number; end: number; lines: number } {
  const start = sourceFile.getLineAndCharacterOfPosition(node.getStart(sourceFile)).line + 1;
  const end = sourceFile.getLineAndCharacterOfPosition(node.getEnd()).line + 1;
  return { start, end, lines: end - start + 1 };
}

type BodyMetrics = FunctionMetrics & { readonly ownNesting: number };

function functionBodyMetrics(functionNode: FunctionLike): BodyMetrics {
  let statements = 0;
  let ownNesting = 0;
  let joined = 0;

  function opensLevel(node: TypeScript.Node, parent: TypeScript.Node): boolean {
    return isControlNode(node) && !isElseIf(node, parent);
  }
  function children({ node, depth, parent }: WalkStep): WalkStep[] {
    if (isFunctionLike(node)) {
      return [];
    }
    const nextDepth = opensLevel(node, parent) ? depth + 1 : depth;
    const headers = headerParts(node);
    return syntaxChildren(node).map((child) => ({
      node: child,
      depth: headers.includes(child) ? nextDepth - 1 : nextDepth,
      parent: node,
    }));
  }
  if (functionNode.body === undefined) {
    return { statements, ownNesting, maxControlNesting: ownNesting };
  }
  const root: WalkStep = { node: functionNode.body, depth: 0, parent: functionNode };
  for (const { node, depth, parent } of depthFirst(root, children)) {
    if (isFunctionLike(node)) {
      joined = Math.max(joined, joinedNesting(node, depth));
      continue;
    }
    if (ts.isStatement(node) && !ts.isBlock(node)) {
      statements += 1;
    }
    const nextDepth = opensLevel(node, parent) ? depth + 1 : depth;
    ownNesting = Math.max(ownNesting, nextDepth);
  }
  return { statements, ownNesting, maxControlNesting: Math.max(ownNesting, joined) };
}

function joinedNesting(callback: FunctionLike, depth: number): number {
  if (!isListCallback(callback)) {
    return 0;
  }
  const last = curriedChain(callback).reduce((_outer, link) => link, callback);
  const { ownNesting, maxControlNesting } = functionBodyMetrics(last);
  const counts = ownNesting <= NESTING_LIMIT && maxControlNesting > 0;
  return counts ? depth + 1 + maxControlNesting : 0;
}

function parentsOf(node: TypeScript.Node): TypeScript.Node[] {
  const parent = parentOf(node);
  return parent === undefined ? [] : [parent];
}

function isEnclosed(unit: TypeScript.Node): boolean {
  let below = unit;
  for (const above of depthFirst(unit, parentsOf)) {
    if (above !== unit && isFunctionLike(above)) {
      return above.body === below;
    }
    below = above;
  }
  return false;
}

function judgedMetrics(unit: FunctionLike, body: FunctionLike): FunctionMetrics {
  const { statements, ownNesting, maxControlNesting } = functionBodyMetrics(body);
  const absorbed = ownNesting <= NESTING_LIMIT && isListCallback(unit) && isEnclosed(unit);
  return { statements, maxControlNesting: absorbed ? ownNesting : maxControlNesting };
}

function passedParameters({ parameters }: TypeScript.SignatureDeclaration): number {
  return parameters.filter(({ name }) => !(ts.isIdentifier(name) && name.text === 'this')).length;
}

function fixedMark(
  parameters: number,
  widest: readonly FunctionLike[],
  fixes: (node: FunctionLike) => boolean,
): { fixedByType?: true } {
  return parameters > 0 && widest.every(fixes) ? { fixedByType: true } : {};
}

export function analyzeSource(source: string, filename: string): SourceAnalysis {
  const sourceFile = parseSource(source, filename);
  const { names } = functionUnits(sourceFile);
  const functions: AnalysisFunction[] = [];
  const classes: AnalysisClass[] = [];
  const fixes = signatureFixes(sourceFile, filename);

  for (const node of depthFirst(sourceFile, syntaxChildren)) {
    if (isFunctionLike(node) && !isCurriedInner(node)) {
      const chain = curriedChain(node);
      const parameters = largest(chain.map(passedParameters));
      const widest = chain.filter((link) => passedParameters(link) === parameters);
      functions.push({
        source: normalizePath(filename),
        function: names.get(node),
        ...location(sourceFile, node),
        parameters,
        ...fixedMark(parameters, widest, fixes),
        ...judgedMetrics(
          node,
          chain.reduce((_outer, link) => link, node),
        ),
      });
    }
    if (ts.isClassDeclaration(node) || ts.isClassExpression(node)) {
      const members = [...node.members];
      classes.push({
        source: normalizePath(filename),
        class: node.name?.getText(sourceFile) ?? '<anonymous>',
        ...location(sourceFile, node),
        members: members.length,
        methods: members.filter(
          (member) =>
            ts.isMethodDeclaration(member) ||
            ts.isConstructorDeclaration(member) ||
            ts.isGetAccessorDeclaration(member) ||
            ts.isSetAccessorDeclaration(member),
        ).length,
      });
    }
  }

  return {
    lines: sourceFile.getLineAndCharacterOfPosition(sourceFile.getEnd()).line + 1,
    functions,
    classes,
  };
}

function productionFiles(root: string, displayRoot: string, layout: StructureLayout): string[] {
  if (!existsSync(root)) {
    return [];
  }
  function projectRelative(absolute: string): string {
    return normalizePath(path.join(displayRoot, relativePath(root, absolute)));
  }
  function skipDirectory(absolute: string, entry: { readonly name: string }): boolean {
    return isExcludedPath(projectRelative(absolute)) || entry.name === '__tests__';
  }
  return [...projectFilesUnder(root, { skipDirectory })]
    .filter((absolute) => {
      const relative = normalizePath(relativePath(root, absolute));
      return (
        !isExcludedPath(projectRelative(absolute)) &&
        layout.isSourceFile(path.posix.join(layout.sourceRoot, relative)) &&
        !layout.isExcluded(normalizePath(path.join(displayRoot, relative)))
      );
    })
    .sort();
}

export function analyzeParsableSource(
  source: string,
  filename: string,
  analyze: (source: string, filename: string) => SourceAnalysis,
): SourceAnalysis | UnparsedSource {
  try {
    return analyze(source, filename);
  } catch (error) {
    if (error instanceof SyntaxError) {
      return { file: filename, reason: error.message.replace(`Unable to parse ${filename}: `, '') };
    }
    throw error;
  }
}

function listedProductionFiles(
  root: string,
  displayRoot: string,
  layout: StructureLayout,
): { readonly path: string; readonly display: string }[] {
  return productionFiles(root, displayRoot, layout).map((file) => ({
    path: file,
    display: normalizePath(path.join(displayRoot, relativePath(root, file))),
  }));
}

function analyzedFiles(
  files: readonly { readonly path: string; readonly display: string }[],
  engine: EngineMetrics | undefined,
): Collected {
  const functions: AnalysisFunction[] = [];
  const classes: AnalysisClass[] = [];
  const unparsed: UnparsedSource[] = [];
  let lines = engine?.lines ?? 0;

  for (const { path: file, display: displayPath } of files) {
    const analysis =
      engine?.analysisOf(displayPath) ??
      analyzeParsableSource(readFileSync(file, 'utf8'), displayPath, analyzeSource);
    if ('reason' in analysis) {
      unparsed.push(analysis);
      continue;
    }
    lines += analysis.lines;
    appendAll(functions, analysis.functions);
    appendAll(classes, analysis.classes);
  }
  return { files: files.length, lines, functions, classes, unparsed };
}

export function analyzeProductionFiles(
  root: string,
  displayRoot: string = root,
  {
    layout = defaultResolvedLayout,
    environment,
  }: { readonly layout?: StructureLayout; readonly environment: Environment },
): ProductionAnalysis {
  const files = listedProductionFiles(root, displayRoot, layout);
  const engine = engineMetrics(files, environment);
  if (isUnanswered(engine)) {
    return productionAnalysis({ ...analyzedFiles([], undefined), files: files.length });
  }
  return productionAnalysis(analyzedFiles(files, engine));
}
