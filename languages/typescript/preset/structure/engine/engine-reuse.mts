import { appendAll } from '../../../../../shared/lists/lists.mts';
import { javascriptOracle } from '../../../../../shared/engine/notices/javascript-oracle.mts';
import type { UNANSWERED } from '../../../../../shared/engine/notices/notice-scope.mts';
import { STRUCTURE_STEP } from './structure-step.mts';
import { readEngineLinesSync } from '../../../../../shared/engine/engine-rows.mts';
import type { Converted, TreeNode, UnitFact } from '../reuse/near-duplicates/typed/tree-types.mts';
import type { DefinitionFact, ExportFacts, ImportFact } from '../reuse/typed/syntax-types.mts';
import {
  engineStepOutput,
  isListable,
  type Environment,
  type ListedFile,
} from '../../../../../shared/engine/engine-files.mts';

export type EngineFileFacts = {
  readonly path: string;
  readonly unparsed?: string;
  readonly definitions: readonly DefinitionFact[];
  readonly imports: readonly ImportFact[];
  readonly dynamicImports: readonly string[];
  readonly exports: ExportFacts;
  readonly jsxTags: readonly string[];
  readonly nearDuplicateUnits: readonly UnitFact[];
};

type ImportedName = { readonly specifier: string; readonly name: string };

type EngineLine = EngineFileFacts | { readonly path?: undefined };

const parseLine: (text: string) => EngineLine = JSON.parse;

function isFileFacts(line: EngineLine): line is EngineFileFacts {
  return typeof line.path === 'string';
}

function importedNames(imports: readonly ImportFact[]): Map<string, ImportedName> {
  const imported = new Map<string, ImportedName>();
  for (const { specifier, defaultName, namespaceName, named } of imports) {
    if (defaultName !== undefined) {
      imported.set(defaultName, { specifier, name: 'default' });
    }
    if (namespaceName !== undefined) {
      imported.set(namespaceName, { specifier, name: '*' });
    }
    for (const { local, imported: name } of named) {
      imported.set(local, { specifier, name });
    }
  }
  return imported;
}

function nodesOf(converted: Converted): readonly TreeNode[] {
  const pending: Converted[] = [converted];
  const nodes: TreeNode[] = [];
  for (const item of pending) {
    if ('kind' in item) {
      nodes.push(item);
    } else {
      appendAll(pending, item);
    }
  }
  return nodes;
}

function resolveNames(
  root: TreeNode,
  imported: ReadonlyMap<string, ImportedName>,
  moduleOf: (specifier: string) => string,
): TreeNode {
  const pending: TreeNode[] = [root];
  for (const node of pending) {
    const name =
      node.binding === 'free' && node.text !== undefined ? imported.get(node.text) : undefined;
    if (name !== undefined) {
      Object.assign(node, { value: `${moduleOf(name.specifier)}#${name.name}` });
    }
    for (const child of node.children) {
      appendAll(pending, nodesOf(child));
    }
  }
  return root;
}

export function resolvedUnits(
  facts: EngineFileFacts,
  moduleOf: (specifier: string) => string,
): UnitFact[] {
  const imported = importedNames(facts.imports);
  return facts.nearDuplicateUnits.map((unit) => ({
    ...unit,
    tree: resolveNames(unit.tree, imported, moduleOf),
  }));
}

export function engineReuseFacts(
  files: readonly ListedFile[],
  environment: Environment,
): Map<string, EngineFileFacts> | typeof UNANSWERED | undefined {
  if (javascriptOracle()) {
    return undefined;
  }
  const listed = files.filter((file) => isListable(file));
  const run = { files: listed, environment, step: STRUCTURE_STEP };
  return engineStepOutput('typescript-reuse', run, (out) => {
    const facts = new Map<string, EngineFileFacts>();
    for (const fact of readEngineLinesSync(out, parseLine)) {
      if (!isFileFacts(fact)) {
        continue;
      }
      if (fact.definitions.some(({ tokens }) => !Array.isArray(tokens))) {
        throw new TypeError('the engine is older than this nitpicker: definitions have no tokens');
      }
      if (fact.unparsed === undefined) {
        facts.set(fact.path, fact);
      }
    }
    return facts;
  });
}
