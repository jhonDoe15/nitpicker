import { statSync } from 'node:fs';
import { valueOr } from '../../../../shared/values/attempt/attempt.mts';
import { fieldOf, parseJson } from '../../../../shared/values/readers.mts';
import { jarKey, sharedDirectory, storedText, storeText } from '../jar-facts/jar-store.mts';
import {
  annotationsFromEngine,
  type EngineAnnotationOptions,
} from './engine/engine-annotations.mts';
import { EMPTY_ANNOTATIONS, scanJarAnnotations, type JarAnnotations } from './jar-annotations.mts';

const SUFFIX = '.annotations.json';

type ClasspathAnnotations = {
  readonly metas: ReadonlyMap<string, readonly string[]>;
  readonly conditions: readonly (readonly [prefix: string, names: readonly string[]])[];
  readonly values: readonly string[];
  readonly prefixes: readonly string[];
};

function isTexts(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((item) => typeof item === 'string');
}

function isTextTable(value: unknown): value is Record<string, string[]> {
  return typeof value === 'object' && value !== null && Object.values(value).every(isTexts);
}

function isCondition(value: unknown): value is [string, string[]] {
  return Array.isArray(value) && typeof value[0] === 'string' && isTexts(value[1]);
}

function factsFrom(document: unknown): JarAnnotations | undefined {
  const metas = fieldOf(document, 'metas');
  const conditions = fieldOf(document, 'conditions');
  const values = fieldOf(document, 'values');
  const prefixes = fieldOf(document, 'prefixes');
  return isTextTable(metas) &&
    Array.isArray(conditions) &&
    conditions.every(isCondition) &&
    isTexts(values) &&
    isTexts(prefixes)
    ? { metas, conditions, values, prefixes }
    : undefined;
}

function storedFacts(
  key: string | undefined,
  directory: string | undefined,
): JarAnnotations | undefined {
  const stored =
    key === undefined || directory === undefined ? undefined : storedText(directory, key, SUFFIX);
  return stored === undefined ? undefined : valueOr(() => factsFrom(parseJson(stored)), undefined);
}

/**
 * The annotation facts of one class path jar, read once per build: the shared build folder keeps them for the other
 * processes of the run, keyed like the other jar facts. A jar that cannot be read has no facts.
 */
export function jarAnnotationsOf(
  file: string,
  directory: string | undefined = sharedDirectory(),
  known?: JarAnnotations,
): JarAnnotations {
  const key = jarKey(file);
  const parsed = storedFacts(key, directory);
  if (parsed !== undefined) {
    return parsed;
  }
  const scanned = known ?? valueOr(() => scanJarAnnotations(file), undefined);
  if (scanned === undefined) {
    return EMPTY_ANNOTATIONS;
  }
  if (key !== undefined && directory !== undefined) {
    storeText({ directory, key, suffix: SUFFIX }, JSON.stringify(scanned));
  }
  return scanned;
}

function isJar(entry: string): boolean {
  return entry.endsWith('.jar') && valueOr(() => statSync(entry).isFile(), false);
}

function dotted(name: string): string {
  return name.replaceAll('/', '.');
}

export function classpathAnnotations(
  classpath: readonly string[],
  directory: string | undefined = sharedDirectory(),
  engine: EngineAnnotationOptions = {},
): ClasspathAnnotations {
  const files = [...new Set(classpath)].filter(isJar);
  const unread = files.filter((file) => storedFacts(jarKey(file), directory) === undefined);
  const scanned = annotationsFromEngine(unread, engine);
  const jars = files.map((jar) => jarAnnotationsOf(jar, directory, factsFrom(scanned.get(jar))));
  return {
    metas: new Map(
      jars.flatMap(({ metas }) =>
        Object.entries(metas).map(([name, types]): [string, string[]] => [
          dotted(name),
          types.map(dotted),
        ]),
      ),
    ),
    conditions: jars.flatMap(({ conditions }) => conditions),
    values: jars.flatMap(({ values }) => values),
    prefixes: jars.flatMap(({ prefixes }) => prefixes),
  };
}
