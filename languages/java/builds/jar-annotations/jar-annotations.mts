import { readBinaryZip, type BinaryZip } from '../../../../shared/archives/zip-entries.mts';
import { attempt } from '../../../../shared/values/attempt/attempt.mts';
import { classAnnotations, type ReadAnnotation } from './class-annotations.mts';

export const CONDITIONAL_ON_PROPERTY =
  'org/springframework/boot/autoconfigure/condition/ConditionalOnProperty';
export const VALUE = 'org/springframework/beans/factory/annotation/Value';
export const CONFIGURATION_PROPERTIES =
  'org/springframework/boot/context/properties/ConfigurationProperties';

export type JarAnnotations = {
  readonly metas: Readonly<Record<string, readonly string[]>>;
  readonly conditions: readonly (readonly [prefix: string, names: readonly string[]])[];
  readonly values: readonly string[];
  readonly prefixes: readonly string[];
};

const BOOT_METADATA = 'META-INF/spring-configuration-metadata.json';
const CLASS_ENTRY = /\.class$/u;
const SKIPPED_ENTRY = /(?:^|\/)(?:module-info|package-info)\.class$|^META-INF\/versions\//u;
const RELEVANT = [CONDITIONAL_ON_PROPERTY, VALUE, CONFIGURATION_PROPERTIES].map((name) =>
  Buffer.from(name),
);
const ANNOTATION_MARK = Buffer.from('RuntimeVisible');

export const EMPTY_ANNOTATIONS: JarAnnotations = {
  metas: {},
  conditions: [],
  values: [],
  prefixes: [],
};

function mentionsAnnotations(bytes: Buffer): boolean {
  return bytes.includes(ANNOTATION_MARK);
}

function mentionsRelevant(bytes: Buffer): boolean {
  return RELEVANT.some((name) => bytes.includes(name));
}

function firstOf(annotation: ReadAnnotation, ...elements: string[]): readonly string[] {
  return elements.flatMap((element) => annotation.strings[element] ?? []);
}

function conditionOf(annotation: ReadAnnotation): [string, readonly string[]] {
  return [annotation.strings['prefix']?.[0] ?? '', firstOf(annotation, 'name', 'value')];
}

export function annotationsOf(entries: Iterable<Buffer>, readsKeys = true): JarAnnotations {
  const metas: Record<string, string[]> = {};
  const conditions: [string, readonly string[]][] = [];
  const values: string[] = [];
  const prefixes: string[] = [];
  for (const bytes of entries) {
    if (!mentionsAnnotations(bytes)) {
      continue;
    }
    const read = attempt(() => classAnnotations(bytes));
    if (!read.ok) {
      continue;
    }
    const { name, isAnnotation, onClass, onMembers } = read.value;
    if (isAnnotation && onClass.length > 0) {
      metas[name] = onClass.map(({ type }) => type);
    }
    if (!readsKeys || !mentionsRelevant(bytes)) {
      continue;
    }
    for (const annotation of [...onClass, ...onMembers]) {
      if (annotation.type === CONDITIONAL_ON_PROPERTY) {
        conditions.push(conditionOf(annotation));
      } else if (annotation.type === VALUE) {
        values.push(...firstOf(annotation, 'value'));
      } else if (annotation.type === CONFIGURATION_PROPERTIES) {
        prefixes.push(...firstOf(annotation, 'prefix', 'value'));
      }
    }
  }
  return { metas, conditions, values, prefixes };
}

function* classBytes(zip: BinaryZip): Generator<Buffer> {
  for (const name of zip.names) {
    const bytes = CLASS_ENTRY.test(name) && !SKIPPED_ENTRY.test(name) ? zip.bytes(name) : undefined;
    if (bytes !== undefined) {
      yield bytes;
    }
  }
}

export function scanJarAnnotations(file: string): JarAnnotations {
  const zip = readBinaryZip(file);
  return annotationsOf(classBytes(zip), !zip.names.has(BOOT_METADATA));
}
