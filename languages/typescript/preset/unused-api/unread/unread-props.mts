import path from 'node:path';
import { firstGroups } from '../../../../../shared/lists/match-pairs.mts';
import type { MemberSite, TargetData } from '../engine/registry-data.mts';
import type { FileInfo, Reference } from '../typed/context-types.mts';

type Files = ReadonlyMap<string, FileInfo>;

const REACT_PROPS = new Set(['children', 'key', 'ref']);
const PLATFORM =
  /\.(?:ios|android|native|web|windows|macos|desktop|mobile|electron|browser|server|client|node|edge)$/u;
const EXPORT_LIST = /\bexport\s*\{([^}]*)\}/gu;
const NAME = /[\w$]+/gu;

function moduleName(fileName: string): string {
  const { dir, name } = path.posix.parse(fileName);
  return path.posix.join(dir, name.replace(PLATFORM, ''));
}

export type Variants = {
  readonly modules: ReadonlySet<string>;
  readonly exported: ReadonlySet<string>;
};

export function platformVariants(files: Files, read: (fileName: string) => string): Variants {
  const production = [...files].filter(([, { role }]) => role === 'production');
  const byModule = Map.groupBy(production, ([fileName]) => moduleName(fileName));
  const varied = [...byModule].filter(([, found]) => found.length > 1);
  const lists = varied
    .flatMap(([, found]) => found)
    .flatMap(([fileName]) => firstGroups(read(fileName), EXPORT_LIST));
  return {
    modules: new Set(varied.map(([name]) => name)),
    exported: new Set(lists.flatMap((list) => list.match(NAME) ?? [])),
  };
}

function namedByCallers(references: readonly Reference[]): ReadonlySet<string> {
  const calls = references.filter(({ kind }) => kind === 'call');
  return new Set(calls.flatMap(({ passes }) => [...(passes?.names ?? [])]));
}

export function unreadMembers(
  target: TargetData,
  { references, variants }: { references: readonly Reference[]; variants: Variants },
): MemberSite[] {
  const isOpen =
    target.kind !== 'component' ||
    target.package?.published === true ||
    variants.exported.has(target.name) ||
    references.some(({ kind }) => kind === 'escape');
  if (isOpen) {
    return [];
  }
  const passed = namedByCallers(references);
  return target.members.filter(
    ({ name, unread, fileName }) =>
      unread &&
      passed.has(name) &&
      !REACT_PROPS.has(name) &&
      !variants.modules.has(moduleName(fileName)),
  );
}
