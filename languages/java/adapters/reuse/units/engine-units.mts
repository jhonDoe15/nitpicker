import { engineEnvironment } from '../../../../../shared/engine/engine-environment.config.mts';
import {
  engineOutput,
  isListable,
  type Environment,
} from '../../../../../shared/engine/engine-files.mts';
import { readEngineLinesSync } from '../../../../../shared/engine/engine-rows.mts';
import type { Unit } from '../../near-duplicates/jvm-types.mts';
import type { Parsed } from '../jvm-reuse-types.mts';
import { pathInside } from '../../review-rules/java-sources.mts';

type EngineUnit = Omit<Unit, 'imports'>;

/** What the engine's `java-reuse` command reads from one Java file. */
export type EngineJavaFile = { readonly units: readonly EngineUnit[]; readonly parsed: Parsed };

type WrittenParsed = Omit<Parsed, 'declaredTypes' | 'memberNames'> & {
  readonly declaredTypes: readonly string[];
  readonly memberNames: readonly string[];
};

/** A file's line; the header line and a file's hand-back line carry no units. */
type FileLine = WrittenParsed & {
  readonly path: string;
  readonly nearDuplicateUnits: readonly EngineUnit[];
};

type EngineLine = FileLine | { readonly path?: string };

const parseLine: (text: string) => EngineLine = JSON.parse;

function fileOf(line: FileLine): EngineJavaFile {
  const { packageName, imports, tokens, headerEnd, definitions } = line;
  return {
    units: line.nearDuplicateUnits,
    parsed: {
      packageName,
      imports,
      tokens,
      headerEnd,
      declaredTypes: new Set(line.declaredTypes),
      memberNames: new Set(line.memberNames),
      definitions,
    },
  };
}

/**
 * The near-duplicate units, definitions and imports of the Java files the engine's
 * `java-reuse` command reads, by file. A file the engine hands back is left out; the result is
 * undefined when the engine is off or fails.
 */
export function engineJavaFiles(
  projectRoot: string,
  files: readonly string[],
  environment: Environment = engineEnvironment(),
): Map<string, EngineJavaFile> | undefined {
  const listed = files
    .map((file) => ({ path: pathInside(projectRoot, file), display: file }))
    .filter((file) => isListable(file));
  return engineOutput('java-reuse', { files: listed, environment }, (out) => {
    const read = new Map<string, EngineJavaFile>();
    for (const line of readEngineLinesSync(out, parseLine)) {
      if ('nearDuplicateUnits' in line) {
        read.set(line.path, fileOf(line));
      }
    }
    return read;
  });
}
