import { readFileSync } from 'node:fs';
import path from 'node:path';
import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import {
  parseProgram,
  withParents,
} from '../../../conventions/measures/parsing/estree-program.mts';
import { parsedTsconfig } from '../../../preset/modules/tsconfig-files.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { decodedText } from '../../../../../shared/source-text/encoding/marked-text.mts';

type Settings = Readonly<Record<string, unknown>>;

const readTsconfig: (configFile: string) => { readonly options: Settings } = parsedTsconfig;
const DECORATOR_METADATA_RULES = ['@typescript-eslint/consistent-type-imports'];

const DECORATOR = /@[A-Za-z_$]/u;

export function hasDecoratorNode(absoluteFile: string): boolean {
  const text = decodedText(readFileSync(absoluteFile));
  if (!DECORATOR.test(text)) {
    return false;
  }
  const parsed = parseProgram(text, absoluteFile);
  return (
    parsed.ast === undefined ||
    withParents(parsed).some((node) => node.type === AST_NODE_TYPES.Decorator)
  );
}

function projectFilesOf(parserOptions: unknown) {
  const project = fieldOf(parserOptions, 'project');
  const tsconfigRootDir = fieldOf(parserOptions, 'tsconfigRootDir');
  if (typeof tsconfigRootDir !== 'string') {
    return [];
  }
  const projects: readonly unknown[] = project === true ? ['tsconfig.json'] : [project].flat();
  return projects
    .filter((name) => typeof name === 'string')
    .map((name) => path.resolve(tsconfigRootDir, name));
}

export type MetadataProjects = { readonly emits: (configFile: string) => boolean };

/** Remembers, per tsconfig, whether it emits decorator metadata, for one package's plan. */
export function metadataProjects(): MetadataProjects {
  const known = new Map<string, boolean>();
  return {
    emits(configFile) {
      const remembered = known.get(configFile);
      if (remembered !== undefined) {
        return remembered;
      }
      const { options } = readTsconfig(configFile);
      const emits =
        options['experimentalDecorators'] === true && options['emitDecoratorMetadata'] === true;
      known.set(configFile, emits);
      return emits;
    },
  };
}

export function metadataRulesOf(
  projects: MetadataProjects,
  config: unknown,
  enabled: Settings,
): readonly string[] {
  const configured = DECORATOR_METADATA_RULES.filter((ruleId) => ruleId in enabled);
  const configFiles = projectFilesOf(
    fieldOf(fieldOf(config, 'languageOptions'), 'parserOptions') ?? {},
  );
  if (configured.length === 0 || !configFiles.some((file) => projects.emits(file))) {
    return [];
  }
  return configured;
}
