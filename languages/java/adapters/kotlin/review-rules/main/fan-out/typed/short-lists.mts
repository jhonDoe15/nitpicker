import type { PropertyFact, SpringView } from '../../../spring/typed/spring-shapes.mts';
import type { Collection, Frame, ProjectIndex } from './fan-out-types.mts';
import { BUILDERS } from './site-names.mts';

const NOT_GROWING = new Set([
  'asIterable',
  'asSequence',
  'distinct',
  'entries',
  'filter',
  'filterIsInstance',
  'filterNot',
  'filterNotNull',
  'indices',
  'keys',
  'map',
  'mapNotNull',
  'reversed',
  'shuffled',
  'sorted',
  'sortedBy',
  'sortedDescending',
  'toList',
  'toSet',
  'values',
  'withIndex',
]);
const COUNTED = /^(?:this\.)?([\p{L}_][\p{L}\p{N}_]*)\??\.(?:size|length|lastIndex|count\(\))$/u;
const IDENTIFIER = /^[\p{L}_][\p{L}\p{N}_]*$/u;
const CONSTANT_NAME = /^_*[A-Z][A-Z0-9_]*$/u;
const START = /^\d+$/u;
const REPEAT = 'repeat';

function countedOwner(text: string | undefined): string | undefined {
  return COUNTED.exec(text?.trim() ?? '')?.[1];
}

function iteratedName({ root, links }: Collection): string | undefined {
  const own = root === 'this' && links[0]?.arguments === undefined;
  const rest = own ? links.slice(1) : links;
  if (!rest.every(({ name }) => NOT_GROWING.has(name))) {
    return undefined;
  }
  return own ? links[0]?.name : root;
}

function countedName(site: Frame): string | undefined {
  if (site.host === REPEAT) {
    return countedOwner(site.argument);
  }
  const collection: Collection | undefined = site.collection;
  if (collection === undefined) {
    return undefined;
  }
  const { range } = collection;
  if (range === undefined) {
    return iteratedName(collection);
  }
  return START.test(range.from.trim()) ? countedOwner(range.to) : undefined;
}

function sizeChecked(site: Frame): boolean {
  const name = countedName(site);
  return name !== undefined && (site.checked ?? []).includes(name);
}

function hidden(view: SpringView, scopeId: number | undefined, name: string): boolean {
  const owner = view.chain(scopeId).find(({ k }) => k === 'class' || k === 'object');
  return (
    view.declaresLocally(scopeId, name) ||
    (owner !== undefined &&
      view.memberPropertiesOf(owner.qualified).some((entry) => entry.name === name))
  );
}

type Declared = {
  var: boolean;
  delegated: boolean;
  initializer?: string | undefined;
  spread?: true | undefined;
};

function isUnchanging(entry: Declared): boolean {
  const fixed = !(entry.var || entry.delegated || entry.spread);
  return fixed && BUILDERS.has(entry.initializer ?? '');
}

function topLevelList(project: ProjectIndex, view: SpringView, name: string): boolean {
  const declared = project.global(view, name);
  return (declared?.view.file.topLevelProperties ?? []).some(
    (entry) => entry.name === name && isUnchanging(entry),
  );
}

type Member = { owner: string; name: string };

function membersNamed(view: SpringView, found: SpringView, member: Member): PropertyFact[] {
  const { owner, name } = member;
  const { package: declaredIn } = found.file;
  const imported = [`${declaredIn}.${owner}`, `${declaredIn}.${owner}.${name}`];
  const visible =
    declaredIn === view.file.package ||
    view.file.imports.some(({ path, all }) =>
      (all ? [declaredIn, imported[0]] : imported).includes(path),
    );
  const owners = new Set([owner, `${owner}.Companion`]);
  return visible
    ? found.file.properties.filter((entry) => entry.name === name && owners.has(entry.owner))
    : [];
}

function objectList(project: ProjectIndex, view: SpringView, member: Member): boolean {
  return project.views
    .flatMap((found) => membersNamed(view, found, member))
    .some((entry) => isUnchanging(entry));
}

function declaredList(project: ProjectIndex, view: SpringView, site: Frame): boolean {
  const { root, links = [], range } = site.collection ?? {};
  if (root === undefined || range !== undefined || !IDENTIFIER.test(root)) {
    return false;
  }
  if (hidden(view, site.parent, root)) {
    return false;
  }
  const [first, ...rest] = links;
  const member =
    first !== undefined &&
    first.arguments === undefined &&
    CONSTANT_NAME.test(first.name) &&
    rest.every(({ name }) => NOT_GROWING.has(name)) &&
    objectList(project, view, { owner: root, name: first.name });
  return (
    member ||
    (CONSTANT_NAME.test(root) &&
      links.every(({ name }) => NOT_GROWING.has(name)) &&
      topLevelList(project, view, root))
  );
}

export function statedShort(project: ProjectIndex, view: SpringView, site: Frame): boolean {
  return sizeChecked(site) || declaredList(project, view, site);
}
