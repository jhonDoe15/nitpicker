import { escapeRegExp } from '../../../../../shared/paths/glob.mts';
import { appendAll } from '../../../../../shared/lists/lists.mts';
import { lastSegment } from '../../kotlin/scan/typed/last-segment.mts';
import type { EntityModel, ProjectSource } from './entity-model.mts';

const SPRING_REPOSITORIES = new Set([
  'Repository',
  'CrudRepository',
  'ListCrudRepository',
  'PagingAndSortingRepository',
  'ListPagingAndSortingRepository',
  'JpaRepository',
]);
const SUPERTYPES = /\binterface\s+(\w+)\b[^{;]+?\bextends\s+([^\s{][^{]*)\{/gu;
const SUPERTYPE = /([\w.]+)\s*(?:<((?:[^<>]|<[^<>]*>)*)>)?/gu;
const ANNOTATIONS =
  /(?:^|[;{}])((?:\s*@[\w.]+(?![\w.])(?:\s*\((?:[^()"]|"(?:[^"\\]|\\.)*"|\([^()]*\))*\))?)*)/u
    .source;
const SIGNATURE = /[^;{}()=@]+?\b(\w+)\s*\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\)[^;{}]*;/u.source;
const METHOD = new RegExp(`${ANNOTATIONS}${SIGNATURE}`, 'gu');
const BULK_CALL = /\bfindAll(?:ById(?:InBatch)?)?\s*\(|::\s*findAll\b|\bfindBy\s*\(/u;
const LITERAL = /"""[\s\S]*?"""|"(?:[^"\\\n]|\\.)*"/gu;
const NATIVE = /\bnativeQuery\s*=\s*true\b|@(?:[\w.]*\.)?NativeQuery\b|\bcreateNativeQuery\s*\(/u;
const UNFINISHED_ROOT = /\b(?:from|join)\s*"$/iu;

type Target = { readonly entity: string; readonly field: string; readonly table: string };

type Repository = { readonly name: string; readonly source: ProjectSource };

function capitalized(name: string): string {
  return name.charAt(0).toUpperCase() + name.slice(1);
}

function filtersDerived(method: string, field: string): boolean {
  if (/^(?:count|exists)\w*By/u.test(method)) {
    return true;
  }
  const predicate = /^(?:find|read|get|query|search|stream|delete|remove)\w*?By(\w+)$/u.exec(
    method,
  );
  const conditions = (predicate?.[1] ?? '').replace(/OrderBy[\s\S]*$/u, '');
  const filtered = new RegExp(
    String.raw`(?:^|And)(?:Id|${escapeRegExp(capitalized(field))}(?:_?Id)?)(?:Equals|Is)?(?=$|And)`,
    'u',
  );
  return !/Or(?=[A-Z])/u.test(conditions) && filtered.test(conditions);
}

function unfilteredQuery(query: string, { entity, field }: Target): boolean {
  const name = escapeRegExp(entity);
  if (new RegExp(String.raw`(?:\bjoin\s+|,\s*)(?:[\w.]*\.)?${name}\s+\w`, 'iu').test(query)) {
    return true;
  }
  const root = new RegExp(
    String.raw`\b(?:from|FROM|From)\s+(?:[\w.]*\.)?${name}\b(?:\s+(?:as\s+|AS\s+)?(?!(?:where|WHERE)\b)(\w+))?`,
    'u',
  ).exec(query);
  if (root === null) {
    return false;
  }
  const where = /\bwhere\b([\s\S]*)/iu.exec(query)?.[1] ?? '';
  const alias = root[1] === undefined ? '' : String.raw`${escapeRegExp(root[1])}\.`;
  const bound = new RegExp(
    String.raw`(?<![\w.])${alias}${escapeRegExp(field)}(?:\.id)?\s*=\s*[:?]`,
    'iu',
  );
  return /\bor\b/iu.test(where) || !bound.test(where);
}

function declaredQueryIsSafe(annotations: string, method: string, target: Target): boolean {
  if (/@(?:[\w.]*\.)?Query\b/u.test(annotations)) {
    const text = [...annotations.matchAll(LITERAL)].map(([literal]) => literal).join(' ');
    return text !== '' && !unfilteredQuery(text.replaceAll('"', ' '), target);
  }
  return filtersDerived(method, target.field);
}

function supertypesOf(clause: string): { name: string; argument: string }[] {
  return [...clause.matchAll(SUPERTYPE)].map(([, name = '', argumentList = '']) => ({
    name: lastSegment(name),
    argument: lastSegment(argumentList.replace(/,[\s\S]*$/u, '').trim()),
  }));
}

function repositoriesOf(source: ProjectSource, target: Target): Repository[] | undefined {
  const found: Repository[] = [];
  for (const [, name = '', clause = ''] of source.text.matchAll(SUPERTYPES)) {
    const supertypes = supertypesOf(clause);
    if (!supertypes.some(({ argument }) => argument === target.entity)) {
      continue;
    }
    if (!supertypes.every((supertype) => SPRING_REPOSITORIES.has(supertype.name))) {
      return undefined;
    }
    found.push({ name, source });
  }
  return found;
}

function methodsAreFiltered({ name, source }: Repository, target: Target): boolean {
  const header = new RegExp(String.raw`\binterface\s+${escapeRegExp(name)}\b[^{]*\{`, 'u').exec(
    source.text,
  );
  if (header === null || source.text.includes('RepositoryRestResource')) {
    return false;
  }
  const body = source.text.slice(header.index + header[0].length - 1);
  return [...body.matchAll(METHOD)].every(([, annotations = '', method = '']) =>
    declaredQueryIsSafe(annotations, method, target),
  );
}

function namesEntity({ text }: ProjectSource, { entity, table }: Target): boolean {
  const name = escapeRegExp(entity);
  const mapped = escapeRegExp(table);
  const literals = [...text.matchAll(LITERAL)].map(([literal]) => literal).join(' ');
  const classLiteral = new RegExp(
    String.raw`(?<!\b(?:find|getReference|getLogger)\s*\(\s*)\b${name}(?:\.class|::class)\b`,
    'u',
  );
  const native =
    NATIVE.test(text) && new RegExp(String.raw`\b(?:${name}|${mapped})\b`, 'iu').test(literals);
  return classLiteral.test(text) || new RegExp(String.raw`\bQ${name}\b`, 'u').test(text) || native;
}

function usedDirectly({ text }: ProjectSource, { entity }: Target): boolean {
  const name = escapeRegExp(entity);
  const outsideClauses = text.replaceAll(SUPERTYPES, ' ');
  const typed = String.raw`Repository\s*<\s*(?:[\w.]*\.)?${name}\s*,`;
  const getter = [
    String.raw`@\s*(?:[\w.]*\.)?(?:OneToMany|ManyToOne|OneToOne|ManyToMany)\b(?:\s*\([^()]*\))?`,
    String.raw`[^;{}=]*?\b${name}\b[^;{}=()]*?\b(?:get|is)\w+\s*\(`,
  ].join('');
  return new RegExp(typed, 'u').test(outsideClauses) || new RegExp(getter, 'u').test(text);
}

function readInBulk({ name }: Repository, sources: readonly ProjectSource[]): boolean {
  const declared = new RegExp(String.raw`\b${escapeRegExp(name)}\s+(\w+)`, 'gu');
  const holders = sources.flatMap(({ text }) =>
    [...text.matchAll(declared)].map(([, holder = '']) => holder),
  );
  const names = [...new Set(holders.length > 0 ? holders : [name])]
    .map((holder) => escapeRegExp(holder))
    .join('|');
  const held = new RegExp(
    String.raw`\b(?:${names})\s*(?:\(\s*\))?\s*(?:\.\s*(?:findAll|findBy)\w*\s*\(|::\s*findAll)`,
    'u',
  );
  const named = new RegExp(String.raw`\b${escapeRegExp(name)}\b`, 'u');
  return sources.some(({ text }) => (named.test(text) && BULK_CALL.test(text)) || held.test(text));
}

export function readsOnlyFiltered({ sources }: EntityModel, target: Target): boolean {
  const repositories: Repository[] = [];
  for (const source of sources) {
    const declared = repositoriesOf(source, target);
    const literals = [...source.text.matchAll(LITERAL)].map(([literal]) => literal);
    const kotlinUse = source.file.endsWith('.kt') && source.text.includes(target.entity);
    if (
      declared === undefined ||
      kotlinUse ||
      namesEntity(source, target) ||
      usedDirectly(source, target) ||
      literals.some((literal) => UNFINISHED_ROOT.test(literal) || unfilteredQuery(literal, target))
    ) {
      return false;
    }
    appendAll(repositories, declared);
  }
  return repositories.every(
    (repository) => methodsAreFiltered(repository, target) && !readInBulk(repository, sources),
  );
}
