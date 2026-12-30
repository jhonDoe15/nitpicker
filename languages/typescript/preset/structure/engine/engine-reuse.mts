import type { UNANSWERED } from '../../../../../shared/engine/notices/notice-scope.mts';
import { structureOutput } from './structure-step.mts';
import { readEngineLinesSync } from '../../../../../shared/engine/engine-rows.mts';
import { readDefinition, type WrittenDefinition } from '../reuse/syntax/read-definitions.mts';
import type { DefinitionFact, ExportFacts, ImportFact } from '../reuse/typed/syntax-types.mts';
import type { Environment, ListedFile } from '../../../../../shared/engine/engine-files.mts';

export type EngineFileFacts = {
  readonly path: string;
  readonly unparsed?: string;
  readonly definitions: readonly DefinitionFact[];
  readonly imports: readonly ImportFact[];
  readonly dynamicImports: readonly string[];
  readonly exports: ExportFacts;
  readonly jsxTags: readonly string[];
};

/**
 * How the engine writes definitions: only what the rules over one tree read, or everything, to compare them with
 * the definitions of another tree.
 */
export type DefinitionForm = 'compact' | 'whole';

const FORM_FLAGS = { compact: '--compact', whole: '--without-units' };

export type ImportedName = { readonly specifier: string; readonly name: string };

type WrittenFacts = Omit<EngineFileFacts, 'definitions'> & {
  readonly definitions: readonly WrittenDefinition[];
};
type EngineLine = WrittenFacts | { readonly path?: undefined };

const parseLine: (text: string) => EngineLine = JSON.parse;

function isFileFacts(line: EngineLine): line is WrittenFacts {
  return typeof line.path === 'string';
}

export function importedNames(imports: readonly ImportFact[]): Map<string, ImportedName> {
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

export function engineReuseFacts(
  files: readonly ListedFile[],
  environment: Environment,
  form: DefinitionForm,
): Map<string, EngineFileFacts> | typeof UNANSWERED | undefined {
  const request = { files, environment, flags: [FORM_FLAGS[form]] };
  return structureOutput('typescript-reuse', request, (out) => {
    const facts = new Map<string, EngineFileFacts>();
    for (const fact of readEngineLinesSync(out, parseLine)) {
      if (isFileFacts(fact) && fact.unparsed === undefined) {
        facts.set(fact.path, { ...fact, definitions: fact.definitions.map(readDefinition) });
      }
    }
    return facts;
  });
}
