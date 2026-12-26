import { readBinaryZip, type BinaryZip } from '../../../../shared/archives/zip-entries.mts';
import { attempt } from '../../../../shared/values/attempt/attempt.mts';
import {
  classAnnotations,
  type ClassAnnotations,
  type ReadAnnotation,
} from './class-annotations.mts';

const CONDITIONAL_ON_PROPERTY =
  'org/springframework/boot/autoconfigure/condition/ConditionalOnProperty';
const VALUE = 'org/springframework/beans/factory/annotation/Value';
const CONFIGURATION_PROPERTIES =
  'org/springframework/boot/context/properties/ConfigurationProperties';

export type JarAnnotations = {
  readonly metas: Readonly<Record<string, readonly string[]>>;
  readonly conditions: readonly (readonly [prefix: string, names: readonly string[]])[];
  readonly values: readonly string[];
  readonly prefixes: readonly string[];
};

const PREFIX = 'prefix';
const NAME = 'name';
const VALUE_ELEMENT = 'value';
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
  return [annotation.strings[PREFIX]?.[0] ?? '', firstOf(annotation, NAME, VALUE_ELEMENT)];
}

function readOne(bytes: Buffer): ClassAnnotations | undefined {
  const read = mentionsAnnotations(bytes) ? attempt(() => classAnnotations(bytes)) : undefined;
  return read?.ok === true ? read.value : undefined;
}

function keysOf(annotations: readonly ReadAnnotation[]): Omit<JarAnnotations, 'metas'> {
  return {
    conditions: annotations.filter(({ type }) => type === CONDITIONAL_ON_PROPERTY).map(conditionOf),
    values: annotations
      .filter(({ type }) => type === VALUE)
      .flatMap((annotation) => firstOf(annotation, VALUE_ELEMENT)),
    prefixes: annotations
      .filter(({ type }) => type === CONFIGURATION_PROPERTIES)
      .flatMap((annotation) => firstOf(annotation, PREFIX, VALUE_ELEMENT)),
  };
}

type EntryFacts = {
  readonly metas: readonly (readonly [string, string[]])[];
  readonly keys: Omit<JarAnnotations, 'metas'>;
};

const NO_KEYS: EntryFacts['keys'] = { conditions: [], values: [], prefixes: [] };

function factsOf(bytes: Buffer, readsKeys: boolean): EntryFacts[] {
  const read = readOne(bytes);
  if (read === undefined) {
    return [];
  }
  const metas: EntryFacts['metas'] =
    read.isAnnotation && read.onClass.length > 0
      ? [[read.name, read.onClass.map(({ type }) => type)]]
      : [];
  const keys =
    readsKeys && mentionsRelevant(bytes) ? keysOf([...read.onClass, ...read.onMembers]) : NO_KEYS;
  return [{ metas, keys }];
}

function annotationsOf(entries: Iterable<Buffer>, readsKeys = true): JarAnnotations {
  const facts = Array.from(entries, (bytes) => factsOf(bytes, readsKeys)).flat();
  return {
    metas: Object.fromEntries(facts.flatMap(({ metas }) => metas)),
    conditions: facts.flatMap(({ keys }) => keys.conditions),
    values: facts.flatMap(({ keys }) => keys.values),
    prefixes: facts.flatMap(({ keys }) => keys.prefixes),
  };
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
