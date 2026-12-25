import { textOf } from '../../../../../../../shared/values/readers.mts';
import { UNBOUNDED_COLLECTION_PROPERTY } from '../../../../../catalog/kotlin/rules/source-rule-names.mts';
import { statementBefore } from '../../collectors/null-map-values.mts';
import { escapeRegExp } from '../../../../../../../shared/paths/glob.mts';
import { type ClassScope, scopesOf } from '../scopes/class-scopes.mts';
import type { Member } from '../scopes/kotlin-scopes.mts';
import type { Located, Ruled, Scanned } from '../../typed/scan-shapes.mts';

const ANNOTATION_LOOKBEHIND = 200;
const MESSAGES = {
  [UNBOUNDED_COLLECTION_PROPERTY]:
    'This property of a singleton bean only ever gains entries, so memory grows for the life of the process. Remove the entry when its request, session or run ends (in `finally` or the destroy function), keep a bounded cache (Caffeine or Guava with a maximum size or expiry), or use a `WeakHashMap` keyed by the object. An exception fits only for a registry filled at startup.',
};
const STEREOTYPE =
  /@(?:Component|Service|Repository|Controller|RestController|Singleton|Configuration)\b/;
const COLLECTION_FACTORIES = [
  'mutable\\w*Of',
  'arrayListOf',
  'hashMapOf',
  'hashSetOf',
  'linkedMapOf',
  'ArrayList',
  'HashMap',
  'HashSet',
  'LinkedList',
  'ConcurrentHashMap',
  'ArrayDeque',
  'LinkedHashMap',
  'LinkedHashSet',
  'ConcurrentLinkedQueue',
  'CopyOnWriteArrayList',
  'Collections\\.synchronized\\w+',
];
const COLLECTION = new RegExp(String.raw`=\s*(?:${COLLECTION_FACTORIES.join('|')})\b`);
const INSPECTING = new RegExp(
  String.raw`(?:^|\.)(?:println|print|info|debug|warn|error|trace|log|format|unmodifiable\w*|` +
    String.raw`containsKey|contains|containsValue|get|getOrDefault|toString|toList|toMap|toSet|` +
    String.raw`count|joinToString|require\w*|check\w*)$`,
);
const STARTUP = /^(?:init|register|setup|configure|load|populate|build)/;
const ADDING =
  '(?:put|add|addAll|putAll|getOrPut|computeIfAbsent|putIfAbsent|merge|offer|push|addFirst|addLast|compute)';
const REMOVING =
  '(?:remove|clear|removeIf|removeAll|retainAll|poll|pop|pollFirst|pollLast|removeFirst|removeLast|evict|invalidate|size|isEmpty)';

function headerBefore(code: string, offset: number): string {
  return statementBefore(code, offset, ANNOTATION_LOOKBEHIND);
}

function annotated(code: string, body: Located): boolean {
  return STEREOTYPE.test(headerBefore(code, body.offset));
}

function adderIn(code: string, scope: ClassScope, name: string): Member | undefined {
  const target = escapeRegExp(name);
  const adds = new RegExp(
    String.raw`\b${target}\s*(?:\.\s*${ADDING}\s*\(\s*[^"'\d\s)]|\[\s*[^"'\d\s\]][^\]]*\]\s*=[^=]|\s*\+=\s*[^"'\d\s])`,
  );
  return scope.functions.find(
    (fn) =>
      !STARTUP.test(fn.name) &&
      !/@PostConstruct\b/.test(headerBefore(code, fn.offset)) &&
      adds.test(code.slice(fn.open, fn.end)),
  );
}

function removes(text: string, name: string): boolean {
  const target = escapeRegExp(name);
  const removing = new RegExp(
    String.raw`\b${target}\s*(?:\??\.\s*${REMOVING}\b|-=|\s*=[^=]|\[[^\]]+\]\s*=\s*null)|\bin\s+${target}\b`,
  );
  return text.split('\n').some((line, index) => {
    const isDeclaration = new RegExp(String.raw`\bva[lr]\s+${target}\b`).test(line);
    const gone = removing.test(line) || handedOver(line, target);
    return index > 0 && !isDeclaration && gone && !isAddCall(line, name);
  });
}

function handedOver(line: string, name: string): boolean {
  const target = escapeRegExp(name);
  const calls = line.matchAll(
    new RegExp(String.raw`([\w.]+)\s*\(([^)\n]*\b${target}\b[^)\n]*)\)`, 'g'),
  );
  return [...calls].some((call) => !INSPECTING.test(textOf(call[1])));
}

function isAddCall(line: string, name: string): boolean {
  return new RegExp(String.raw`\b${escapeRegExp(name)}\s*\.\s*${ADDING}\s*\(`).test(line);
}

export function unboundedCollectionProperty(scanned: Scanned): Ruled[] {
  const { code } = scanned;
  return scopesOf(code)
    .filter((scope) => annotated(code, scope.body))
    .flatMap((scope) => {
      const text = code.slice(scope.body.open, scope.body.end);
      return scope.properties
        .filter(
          (property) =>
            COLLECTION.test(property.text) &&
            adderIn(code, scope, property.name) !== undefined &&
            !removes(text, property.name),
        )
        .map((property) => ({ rule: UNBOUNDED_COLLECTION_PROPERTY, offset: property.offset }));
    });
}

export const kotlinSourceRules = { messages: MESSAGES, main: [unboundedCollectionProperty] };
