import { annotationIn, typeName } from '../../spring-names.mts';
import { entriesOf } from '../../spring-scopes.mts';
import { ASYNC, BEAN } from '../../spring-types.mts';
import type {
  AnnotationHolder,
  ClassFact,
  Fqns,
  FunctionFact,
  ProjectClass,
  SourceFile,
  SpringView,
} from '../../typed/spring-shapes.mts';

const PRIVATE = 'private';
const NOT_INHERITED = new Set(['abstract', PRIVATE]);

function directlyAbove(view: SpringView, { file, declared }: ProjectClass): ProjectClass[] {
  const scope = view.scopedTo(file);
  return declared.supers
    .map((text) => scope.projectClass(typeName(text)))
    .filter((above) => above !== undefined);
}

function withClassesAbove(view: SpringView, declared: ClassFact): ProjectClass[] {
  const found: ProjectClass[] = [{ file: view.file, declared }];
  const seen = new Set([declared.qualified]);
  for (const below of found) {
    const unseen = directlyAbove(view, below).filter(
      (above) => !seen.has(above.declared.qualified),
    );
    for (const above of unseen) {
      seen.add(above.declared.qualified);
      found.push(above);
    }
  }
  return found;
}

function functionsIn({ file, declared }: ProjectClass): FunctionFact[] {
  return file.functions.filter(({ owner }) => owner === declared.qualified);
}

function carries(
  view: SpringView,
  { file, holder }: { readonly file: SourceFile; readonly holder: AnnotationHolder },
  fqns: Fqns,
): boolean {
  const scope = view.scopedTo(file);
  const entries = entriesOf(holder);
  return (
    annotationIn(scope.resolve, entries, fqns) !== undefined ||
    entries.some((entry) => scope.metaAnnotated(typeName(entry.type ?? entry.name), fqns))
  );
}

function isInherited({ modifiers, visibility }: FunctionFact): boolean {
  return visibility !== PRIVATE && !modifiers.some((modifier) => NOT_INHERITED.has(modifier));
}

function slotOf({ name, parameters }: FunctionFact): string {
  return `${name}:${String(parameters.length)}`;
}

export function declaresBean(view: SpringView, declared: ClassFact): boolean {
  const redeclared = new Set<string>();
  return withClassesAbove(view, declared).some((found, depth) => {
    const own = functionsIn(found);
    const declares = own.some(
      (fn) =>
        (depth === 0 || (isInherited(fn) && !redeclared.has(slotOf(fn)))) &&
        carries(view, { file: found.file, holder: fn }, BEAN),
    );
    for (const fn of own) {
      redeclared.add(slotOf(fn));
    }
    return declares;
  });
}

export function runsAsync(view: SpringView, fn: FunctionFact): boolean {
  if (carries(view, { file: view.file, holder: fn }, ASYNC)) {
    return true;
  }
  const owner = view.classes.get(fn.owner);
  return (
    owner !== undefined &&
    withClassesAbove(view, owner).some(
      (found) =>
        carries(view, { file: found.file, holder: found.declared }, ASYNC) ||
        functionsIn(found).some(
          (above) =>
            above.name === fn.name &&
            above.parameters.length === 0 &&
            above.visibility !== PRIVATE &&
            carries(view, { file: found.file, holder: above }, ASYNC),
        ),
    )
  );
}
