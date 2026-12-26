import path from 'node:path';
import { entityModel, type EntityModel, type EntityRelation } from './entity-model.mts';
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

export function withoutBackReferences(
  findings: readonly JavaFinding[],
  { projectRoot, sourceRoots = [] }: { projectRoot: string; sourceRoots?: readonly string[] },
): JavaFinding[] {
  let model: EntityModel | undefined;
  return findings.filter((finding) => {
    if (finding.tool !== 'pmd' || finding.rule !== RULE || !finding.path.endsWith('.java')) {
      return true;
    }
    model ??= entityModel(projectRoot, sourceRoots);
    const file = path.resolve(projectRoot, finding.path);
    const line = finding.location?.line ?? 1;
    const relation = model.relations.find(
      (found) => path.resolve(found.file) === file && found.first <= line && line <= found.last,
    );
    return relation === undefined || !isBackReference(model, relation);
  });
}
