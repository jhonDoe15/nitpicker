import path from 'node:path';
import type { MemberSite, TargetData } from '../engine/registry-data.mts';
import type { FileInfo, Reference } from '../typed/context-types.mts';

type Files = ReadonlyMap<string, FileInfo>;

const REACT_PROPS = new Set(['children', 'key', 'ref']);
const PLATFORM =
  /\.(?:ios|android|native|web|windows|macos|desktop|mobile|electron|browser|server|client|node|edge)$/u;

function moduleName(fileName: string): string {
  const { dir, name } = path.posix.parse(fileName);
  return path.posix.join(dir, name.replace(PLATFORM, ''));
}

export function platformModules(files: Files): ReadonlySet<string> {
  const production = [...files].filter(([, { role }]) => role === 'production');
  const byModule = Map.groupBy(production, ([fileName]) => moduleName(fileName));
  return new Set([...byModule].filter(([, found]) => found.length > 1).map(([name]) => name));
}

function namedByCallers(references: readonly Reference[]): ReadonlySet<string> {
  const calls = references.filter(({ kind }) => kind === 'call');
  return new Set(calls.flatMap(({ passes }) => [...(passes?.names ?? [])]));
}

export function unreadMembers(
  target: TargetData,
  { references, modules }: { references: readonly Reference[]; modules: ReadonlySet<string> },
): MemberSite[] {
  const isOpen =
    target.kind !== 'component' ||
    target.package?.published === true ||
    references.some(({ kind }) => kind === 'escape');
  if (isOpen) {
    return [];
  }
  const passed = namedByCallers(references);
  return target.members.filter(
    ({ name, unread, fileName }) =>
      unread && passed.has(name) && !REACT_PROPS.has(name) && !modules.has(moduleName(fileName)),
  );
}
