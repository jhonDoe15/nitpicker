import { isProjectRoot, rootOf } from '../../layout/source-root/root-paths.mts';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { containedPath } from '../../../../../shared/paths/contained-path.mts';
import { ts } from '../../../typescript-api/typescript-api.mts';
import { projectFilesUnder } from '../../../../../shared/project-files/project-files.mts';
import { escapeRegExp } from '../../../../../shared/paths/glob.mts';
import { existingRoots } from '../../layout.mts';
import { isNonProductionFolder, isReuseProductionPath } from './reuse-paths.mts';
import { fileDefinitions } from './syntax/definitions.mts';
import { readDefinition } from './syntax/read-definitions.mts';
import { fileDynamicImports, fileExports, fileImports } from '../../syntax/module-facts.mts';
import { jsxTagNames, referencePositions } from '../../syntax/references.mts';
import { nearDuplicateUnits } from './near-duplicates/units.mts';
import type TypeScript from 'typescript';
import {
  engineFunctions,
  type FunctionSource,
  type ProjectFunctions,
} from '../engine/engine-functions.mts';
import {
  type DefinitionForm,
  engineReuseFacts,
  type EngineFileFacts,
  importedNames,
} from '../engine/engine-reuse.mts';
import { javascriptOracle } from '../../../../../shared/engine/notices/javascript-oracle.mts';
import { isUnanswered } from '../../../../../shared/engine/notices/notice-scope.mts';
import type { Environment } from '../../../../../shared/engine/engine-files.mts';
import type { Definition } from './typed/syntax-types.mts';
import type {
  BaselineFile,
  ModuleOf,
  ReuseFact,
  ReuseLayout,
  SvgFile,
  SvgSize,
} from './typed/reuse-types.mts';

function manifestDirectory(projectRoot: string, file: string): string | undefined {
  const directory = path.posix.dirname(file);
  const parts = directory === '.' ? [] : directory.split('/');
  const candidates = [...parts.keys()].map((depth) =>
    parts.slice(0, parts.length - depth).join('/'),
  );
  return [...candidates, ''].find((candidate) =>
    existsSync(path.join(projectRoot, candidate, 'package.json')),
  );
}

function packageRootFinder(projectRoot: string, layout: ReuseLayout): (file: string) => string {
  const known = new Map<string, string>();
  return (file) => {
    const directory = path.posix.dirname(file);
    const cached = known.get(directory);
    if (cached !== undefined) {
      return cached;
    }
    const sourceRoot = rootOf(layout.sourceRoots, file);
    const fallback = sourceRoot === undefined || isProjectRoot(sourceRoot) ? '' : sourceRoot;
    const found = manifestDirectory(projectRoot, file) ?? fallback;
    known.set(directory, found);
    return found;
  };
}

function usedLocally(
  definition: Pick<Definition, 'name' | 'span'>,
  references: ReadonlyMap<string, readonly number[]>,
): boolean {
  const [start, end] = definition.span;
  return (references.get(definition.name) ?? []).some((at) => at < start || at >= end);
}

function insideRoot(root: string, file: string): string {
  return containedPath(path.resolve(root), file, {
    outside: (outside) => `${outside} is outside ${root}`,
  });
}

function parsedFile(projectRoot: string, file: string): TypeScript.SourceFile {
  const text = readFileSync(insideRoot(projectRoot, file), 'utf8');
  return ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true);
}

export function baselineFileReader({
  projectRoot,
  baselineRoot,
  baselinePaths,
}: {
  readonly projectRoot: string;
  readonly baselineRoot: string;
  readonly baselinePaths: ReadonlyMap<string, string>;
}): (file: string) => BaselineFile {
  const unknown: BaselineFile = { unchanged: false, definitions: [] };
  return (file) => {
    const baselinePath = baselinePaths.get(file) ?? file;
    const baselineFull = insideRoot(baselineRoot, baselinePath);
    if (!existsSync(baselineFull)) {
      return unknown;
    }
    const unchanged =
      readFileSync(baselineFull, 'utf8') === readFileSync(insideRoot(projectRoot, file), 'utf8');
    const definitions = unchanged ? [] : fileDefinitions(parsedFile(baselineRoot, baselinePath));
    return { unchanged, definitions };
  };
}

function fileFacts(
  { projectRoot, moduleOf }: { readonly projectRoot: string; readonly moduleOf: ModuleOf },
  file: string,
  packageRoot: string,
): ReuseFact {
  const sourceFile = parsedFile(projectRoot, file);
  const references = referencePositions(sourceFile);
  return {
    path: file,
    packageRoot,
    definitions: fileDefinitions(sourceFile).map(({ span, ...definition }) =>
      readDefinition({
        ...definition,
        usedLocally: usedLocally({ name: definition.name, span }, references),
      }),
    ),
    imports: fileImports(sourceFile),
    dynamicImports: fileDynamicImports(sourceFile),
    exports: fileExports(sourceFile),
    jsxTags: jsxTagNames(sourceFile),
    nearDuplicateUnits: nearDuplicateUnits(sourceFile, file, {
      moduleOf: (specifier) => moduleOf(specifier, file),
    }),
  };
}

function engineFact(fact: EngineFileFacts, packageRoot: string): ReuseFact {
  return {
    path: fact.path,
    packageRoot,
    definitions: fact.definitions,
    imports: fact.imports,
    dynamicImports: fact.dynamicImports,
    exports: fact.exports,
    jsxTags: new Set(fact.jsxTags),
  };
}

export function productionFacts(
  projectRoot: string,
  {
    layout,
    moduleOf,
    environment,
    form,
  }: {
    readonly layout: ReuseLayout;
    readonly moduleOf: ModuleOf;
    readonly environment: Environment;
    readonly form: DefinitionForm;
  },
): ReuseFact[] {
  const packageRootOf = packageRootFinder(projectRoot, layout);
  const files = layout
    .projectCodeFiles(projectRoot, layout.sourceRoots)
    .filter((file) => layout.isSourceFile(file) && isReuseProductionPath(file));
  const listed = files.map((file) => ({ path: insideRoot(projectRoot, file), display: file }));
  const engine = engineReuseFacts(listed, environment, form);
  if (isUnanswered(engine)) {
    return [];
  }
  return files.map((file) => {
    const fact = engine?.get(file);
    return fact === undefined
      ? fileFacts({ projectRoot, moduleOf }, file, packageRootOf(file))
      : engineFact(fact, packageRootOf(file));
  });
}

function functionSources(
  { path: display, imports, nearDuplicateUnits: units }: ReuseFact,
  { projectRoot, moduleOf }: { readonly projectRoot: string; readonly moduleOf: ModuleOf },
): FunctionSource[] {
  if (units !== undefined) {
    return units.map((unit) => ({ unit }));
  }
  const names = [...importedNames(imports)].map(
    ([local, { specifier, name }]) => [local, `${moduleOf(specifier, display)}#${name}`] as const,
  );
  return [{ path: insideRoot(projectRoot, display), display, names: Object.fromEntries(names) }];
}

export function productionFunctions(
  facts: readonly ReuseFact[],
  {
    environment,
    ...context
  }: {
    readonly projectRoot: string;
    readonly moduleOf: ModuleOf;
    readonly environment: Environment;
  },
): ProjectFunctions {
  if (javascriptOracle()) {
    return { units: facts.flatMap(({ nearDuplicateUnits: units }) => units ?? []) };
  }
  return engineFunctions(
    facts.flatMap((fact) => functionSources(fact, context)),
    environment,
  );
}

const SVG_TAG = /<svg\b[^>]*>/iu;
const SVG_HEAD_CHARACTERS = 4096;

function attributeNumbers(tag: string, name: string): number[] {
  const value = new RegExp(`\\s${escapeRegExp(name)}\\s*=\\s*["']([^"']*)["']`, 'iu').exec(
    tag,
  )?.[1];
  return value === undefined
    ? []
    : value
        .split(/[\s,]+/u)
        .map((part) => Number.parseFloat(part))
        .filter((number) => !Number.isNaN(number));
}

function svgSize(text: string): SvgSize {
  const tag = SVG_TAG.exec(text.slice(0, SVG_HEAD_CHARACTERS))?.[0] ?? '';
  const [, , boxWidth, boxHeight] = attributeNumbers(tag, 'viewBox');
  const [width] = attributeNumbers(tag, 'width');
  const [height] = attributeNumbers(tag, 'height');
  return boxWidth === undefined ? { width, height } : { width: boxWidth, height: boxHeight };
}

function relativePath(projectRoot: string, absolute: string): string {
  return path.relative(projectRoot, absolute).split(path.sep).join('/');
}

export function svgFiles(projectRoot: string, layout: ReuseLayout): SvgFile[] {
  function isSkipped(relative: string): boolean {
    return (
      layout.isExcluded(relative) ||
      layout.isTestPath(relative) ||
      layout.isGeneratedPath(relative) ||
      isNonProductionFolder(relative)
    );
  }
  return existingRoots(projectRoot, layout.sourceRoots)
    .flatMap((root) => [
      ...projectFilesUnder(path.join(projectRoot, root), {
        skipDirectory: (absolute) => isSkipped(relativePath(projectRoot, absolute)),
      }),
    ])
    .map((absolute) => relativePath(projectRoot, absolute))
    .filter((relative) => /\.svg$/iu.test(relative) && !isSkipped(relative))
    .toSorted()
    .map((relative) => ({
      path: relative,
      size: svgSize(readFileSync(path.join(projectRoot, relative), 'utf8')),
    }));
}
