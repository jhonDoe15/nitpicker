import path from 'node:path';
import { entityModel, modelFiles, type EntityModel, type EntityRelation } from './entity-model.mts';
import { droppedByEngine, type Asked } from './engine-back-references.mts';
import type { EngineAnnotationOptions } from '../../../builds/jar-annotations/engine/engine-annotations.mts';
import { readsOnlyFiltered } from './query-roots.mts';
import type { JavaFinding } from '../../typed/java-values.mts';
import { present } from '../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';

const RULE = 'JpaLazyFetching';
const OWNING = new Set(['ManyToOne', 'OneToOne']);
const MAPPED_BY = /\bmappedBy\s*=\s*"(\w+)"/u;
const EAGER = /\bFetchType\s*\.\s*EAGER\b|\bfetch\s*=\s*EAGER\b/u;
const RENAMED = /@\s*(?:[\w.]*\.)?Entity\s*\(\s*(?:name\s*=\s*)?"/u;
const TABLE = /@\s*(?:[\w.]*\.)?Table\s*\([^)]*?\bname\s*=\s*"[\\"`]*(\w+)/u;

function mappedBy({ settings }: EntityRelation): string | undefined {
  return MAPPED_BY.exec(settings)?.[1];
}

function snakeCase(name: string): string {
  return name.replaceAll(/(?<=[a-z0-9])(?=[A-Z])/gu, '_');
}

function isSubclassedOrInherits({ sources }: EntityModel, entity: string): boolean {
  const declarations = sources.flatMap((source) => source.declarations);
  const own = declarations.filter(({ name }) => name === entity);
  const parents = new Set(own.map(({ superclass }) => superclass));
  return (
    own.length !== 1 ||
    declarations.some(({ superclass }) => superclass === entity) ||
    declarations.some(({ name, persistent, text, open }) => {
      return persistent && parents.has(name) && /@(?:[\w.]*\.)?Entity\b/u.test(text.slice(0, open));
    })
  );
}

function isOnlyInverse(model: EntityModel, relation: EntityRelation): boolean {
  const { owner: entity, element: target, field } = relation;
  const inbound = model.relations.filter(({ element }) => element === entity);
  return (
    inbound.length === 1 &&
    inbound.every(
      (found) =>
        found.owner === target &&
        found.annotation === 'OneToMany' &&
        mappedBy(found) === field &&
        !EAGER.test(found.settings),
    )
  );
}

function isBackReference(model: EntityModel, relation: EntityRelation): boolean {
  const { owner: entity, field } = relation;
  if (!OWNING.has(relation.annotation) || mappedBy(relation) !== undefined) {
    return false;
  }
  if (!isOnlyInverse(model, relation) || isSubclassedOrInherits(model, entity)) {
    return false;
  }
  const declaring = present(model.sources.find(({ file }) => file === relation.file)).text;
  if (RENAMED.test(declaring)) {
    return false;
  }
  const table = TABLE.exec(declaring)?.[1] ?? snakeCase(entity);
  return readsOnlyFiltered(model, { entity, field, table });
}

function byNode(
  asked: readonly Asked[],
  { projectRoot, sourceRoots }: { projectRoot: string; sourceRoots: readonly string[] },
): ReadonlySet<number> {
  const model = entityModel(projectRoot, sourceRoots);
  const dropped = asked.flatMap(({ file, line }, index) => {
    const relation = model.relations.find(
      (found) => path.resolve(found.file) === file && found.first <= line && line <= found.last,
    );
    return relation !== undefined && isBackReference(model, relation) ? [index] : [];
  });
  return new Set(dropped);
}

function mayBeBackReference({ tool, rule, path: file }: JavaFinding): boolean {
  return tool === 'pmd' && rule === RULE && file.endsWith('.java');
}

export function withoutBackReferences(
  findings: readonly JavaFinding[],
  {
    projectRoot,
    sourceRoots = [],
    engine,
  }: {
    projectRoot: string;
    sourceRoots?: readonly string[];
    engine?: EngineAnnotationOptions;
  },
): JavaFinding[] {
  const candidates = findings.filter(mayBeBackReference);
  if (candidates.length === 0) {
    return [...findings];
  }
  const asked = candidates.map((finding) => ({
    file: path.resolve(projectRoot, finding.path),
    line: finding.location?.line ?? 1,
  }));
  const dropped =
    droppedByEngine(modelFiles(projectRoot, sourceRoots), asked, engine) ??
    byNode(asked, { projectRoot, sourceRoots });
  const removed = new Set(candidates.filter((_, index) => dropped.has(index)));
  return findings.filter((finding) => !removed.has(finding));
}
