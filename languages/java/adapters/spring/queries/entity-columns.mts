import {
  blankBlockBodies,
  pathInside,
  readJavaSource,
  sourceFilesUnder,
} from '../../review-rules/java-sources.mts';
import { bodyClosing } from '../proxies/java-declarations.mts';
import type { EntityColumns, PersistentClass } from './query-types.mts';
import { textOf } from '../../../../../shared/values/readers.mts';

const PERSISTENT_CLASS =
  /@(?:[\w.]*\.)?(?:Entity|Embeddable|MappedSuperclass)\b(?:\s*\([^()]*\))?[^{;]*?\bclass\s+([A-Za-z_$][\w$]*)/gu;
const ANNOTATION_ARGUMENTS = /@[\w.]+\s*\([^()]*\)/gu;
const ANNOTATION = /@[\w.]+/gu;
const TRANSIENT_ANNOTATION = /@(?:[\w.]*\.)?Transient\b/u;
const SKIPPED_FIELD = /\b(?:static|transient)\b/u;
const FIELD = /([A-Za-z_$][\w$.]*)(?:\s*\[\s*\])*\s+([A-Za-z_$][\w$]*)$/u;
const GENERICS = /<[^<>]*>/gu;
const GETTER = /\b((?:get|is)\p{Lu}[\w$]*)\s*\(\s*\)/gu;

function withoutNested(text: string, pattern: RegExp, replacement: string): string {
  const depth = text.split('').filter((character) => character === '(' || character === '<');
  return [...depth, ''].reduce((current) => current.replaceAll(pattern, () => replacement), text);
}

function withoutAnnotations(text: string): string {
  return withoutNested(text, ANNOTATION_ARGUMENTS, ' ').replaceAll(ANNOTATION, ' ');
}

function withoutGenerics(text: string): string {
  return withoutNested(text, GENERICS, '');
}

function topLevelParts(text: string): string[] {
  const parts = [''];
  let depth = 0;
  for (const character of text) {
    depth += '([{'.includes(character) ? 1 : 0;
    depth -= ')]}'.includes(character) ? 1 : 0;
    if (depth === 0 && character === ',') {
      parts.push('');
    } else {
      parts.push(`${String(parts.pop())}${depth === 0 ? character : ' '}`);
    }
  }
  return parts;
}

function fields(declaration: string): [string, string][] {
  if (TRANSIENT_ANNOTATION.test(declaration)) {
    return [];
  }
  const parts = topLevelParts(withoutGenerics(withoutAnnotations(declaration))).map((part) =>
    String(part.split('=')[0]).trim(),
  );
  const plain = parts.join(',');
  if (plain === '' || plain.includes('(') || plain.includes('{') || SKIPPED_FIELD.test(plain)) {
    return [];
  }
  const [first = '', ...others] = parts;
  const match = FIELD.exec(first.trim());
  if (match === null) {
    return [];
  }
  const type = String(match[1]).replace(/^.*\./su, '');
  return [String(match[2]), ...others.map((name) => name.trim())].map((name): [string, string] => [
    name,
    type,
  ]);
}

function classesIn(text: string): PersistentClass[] {
  return [...text.matchAll(PERSISTENT_CLASS)].map((match) => {
    const open = text.indexOf('{', match.index + match[0].length);
    const body = open < 0 ? '' : text.slice(open + 1, bodyClosing(text, open));
    const members = blankBlockBodies(body);
    return {
      name: String(match[1]),
      fields: new Map(members.split(/[;}]/u).flatMap((declaration) => fields(declaration))),
      getters: [...members.matchAll(GETTER)].map((getter) => String(getter[1])),
    };
  });
}

function propertyNames(getter: string): string[] {
  const rest = getter.replace(/^(?:get|is)/u, '');
  return [`${rest.charAt(0).toLowerCase()}${rest.slice(1)}`, getter];
}

function columnType(declared: PersistentClass, getter: string): string | undefined {
  const name = propertyNames(getter).find((candidate) => declared.fields.has(candidate));
  return name === undefined ? undefined : declared.fields.get(name);
}

function computedGetters(classes: readonly PersistentClass[]): Set<string> {
  return new Set(
    classes.flatMap((declared) =>
      declared.getters.filter((getter) => columnType(declared, getter) === undefined),
    ),
  );
}

function walks(
  classes: ReadonlyMap<string, PersistentClass>,
  declared: PersistentClass | undefined,
  getters: readonly string[],
): boolean {
  let current = declared;
  for (const getter of getters) {
    const type = current === undefined ? undefined : columnType(current, getter);
    if (type === undefined) {
      return false;
    }
    current = classes.get(type);
  }
  return true;
}

function persistentClasses(
  projectRoot: string,
  roots: readonly string[],
): Map<string, PersistentClass> {
  const files = [...new Set(roots)].flatMap((root) =>
    sourceFilesUnder(pathInside(projectRoot, root), ['.java']),
  );
  return new Map(
    files
      .flatMap((file) => classesIn(textOf(readJavaSource(file))))
      .map((declared): [string, PersistentClass] => [declared.name, declared]),
  );
}

export function entityColumns(projectRoot: string, roots: readonly string[]): EntityColumns {
  const classes = persistentClasses(projectRoot, roots);
  const computed = computedGetters([...classes.values()]);
  return {
    readsColumns: (getters) =>
      getters.every((getter) => !computed.has(getter)) &&
      [...classes.values()].some((declared) => walks(classes, declared, getters)),
    isColumnOf: (type, getter) =>
      !computed.has(getter) && walks(classes, classes.get(type.replace(/^.*\./su, '')), [getter]),
  };
}
