import { FIELD_LOCKING_RULE } from '../../../../../catalog/rules/review-rule-names.mts';
import { present } from '../../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import type { KotlinFile } from '../../typed/kotlin-fact-types.mts';
import type { ReviewFinding, RuleOptions } from '../../typed/review-finding-types.mts';
import type { ClassScope, FieldWrite, LockedCall } from './locking-types.mts';
import type { ClassIndex, LockSite } from './locking-sites.mts';
import { classView, enclosingClass, heldLocks, unitOf } from './lock-scopes.mts';

const CONCURRENT_TYPE = String.raw`Atomic\w*|Concurrent\w*|CopyOnWrite\w*|(?:Long|Double)(?:Adder|Accumulator)`;
const CONCURRENT = new RegExp(
  String.raw`^(?:[\w.]+\.)?(?:${CONCURRENT_TYPE}|\w*Blocking(?:Queue|Deque))\b`,
  'u',
);

type Entry = {
  write: FieldWrite;
  klass: ClassScope;
  volatile: boolean;
  held: string[];
  member: string;
};

type LockedWrite = { readonly member: string; readonly lock: string };

function message({
  member,
  name,
  locked,
}: {
  member: string;
  name: string;
  locked: LockedWrite;
}): string {
  return `\`${member}\` writes \`${name}\` without a lock, while \`${locked.member}\` writes it holding \`${locked.lock}\`: a thread that writes here races with the locked writer, so an update is lost or another thread sees a stale value. Hold the same lock for every write of the property (\`synchronized(lock) { }\`, \`lock.withLock { }\` or \`@Synchronized\`), or make it an atomic or concurrent type (\`AtomicLong\`, \`LongAdder\`, \`ConcurrentHashMap\`).`;
}

function isConcurrent(property: {
  type?: string | undefined;
  initializer?: string | undefined;
}): boolean {
  return [property.type, property.initializer].some(
    (text) => typeof text === 'string' && CONCURRENT.test(text),
  );
}

function properties(klass: ClassScope, { file, view }: LockSite): Map<string, boolean> {
  const declared = file.properties
    .filter(({ owner }) => owner === klass.qualified)
    .filter((property) => property.var && !property.delegated && !isConcurrent(property))
    .map((property): [string, boolean] => [
      property.name,
      (property.annotations ?? []).includes('Volatile'),
    ]);
  const parameters = (view.get(klass.qualified)?.primaryParameters ?? [])
    .filter((parameter) => parameter.property === 'var' && !isConcurrent(parameter))
    .map((parameter): [string, boolean] => [
      parameter.name,
      (parameter.annotations ?? []).includes('Volatile'),
    ]);
  return new Map([...declared, ...parameters]);
}

function writesOf(file: KotlinFile, view: ClassIndex): Entry[] {
  return (file.fieldWrites ?? []).flatMap((write) => {
    const klass = enclosingClass(write);
    const unit = unitOf(write);
    if (klass === undefined || unit?.k !== 'fun' || unit.name === '<init>') {
      return [];
    }
    if (!write.viaThis && write.locals.includes(write.target)) {
      return [];
    }
    const site = { file, view };
    const volatile = properties(klass, site).get(write.target);
    const { held, opaque } = heldLocks(write, { klass, site });
    return volatile === undefined || opaque || write.explicitLock
      ? []
      : [{ write, klass, volatile, held, member: unit.name ?? '' }];
  });
}

function callsIn(calls: readonly LockedCall[] | undefined, klass: string): LockedCall[] {
  return (calls ?? []).filter((call) => enclosingClass(call)?.qualified === klass);
}

function within(call: LockedCall, klass: string): boolean {
  return call.scopes.some(({ qualified }) => qualified === klass);
}

function onlyFrom(
  sites: readonly LockedCall[],
  name: string,
  { locked, reached }: { locked: readonly LockedCall[]; reached: ReadonlySet<string> },
): boolean {
  const own = sites.filter((call) => call.name === name);
  return (
    own.length > 0 &&
    own.every((call) => locked.includes(call) || reached.has(unitOf(call)?.name ?? ''))
  );
}

function reachedOnlyLocked(file: KotlinFile, klass: string): Set<string> {
  const locked = callsIn(file.lockedCalls, klass);
  const open = (file.openCalls ?? []).filter((call) => within(call, klass));
  const own = file.functions.filter(({ owner }) => owner === klass);
  const candidates = own.filter(({ name }) =>
    own.every((other) => other.name !== name || other.visibility === 'private'),
  );
  const sites = [...locked, ...open];
  return candidates.reduce<Set<string>>(
    (reached) =>
      new Set([
        ...reached,
        ...candidates
          .filter(({ name }) => onlyFrom(sites, name, { locked, reached }))
          .map(({ name }) => name),
      ]),
    new Set(),
  );
}

function calledLocked(entry: Entry, file: KotlinFile): boolean {
  const klass = entry.klass.qualified;
  return (
    callsIn(file.lockedCalls, klass).some((call) => call.name === entry.member) ||
    reachedOnlyLocked(file, klass).has(entry.member)
  );
}

function singleWrite({ write }: Entry): boolean {
  return write.operator === '=' && !write.readsTarget;
}

function fieldKey({ klass, write }: Entry): string {
  return `${klass.qualified}\0${write.target}`;
}

function lockedWrites(writes: readonly Entry[]): Map<string, LockedWrite> {
  const locked = new Map<string, LockedWrite>();
  for (const entry of writes) {
    const lock = entry.held.find((key) => key !== '?');
    if (lock !== undefined && !locked.has(fieldKey(entry))) {
      locked.set(fieldKey(entry), { member: entry.member, lock });
    }
  }
  return locked;
}

function isGuarded(entry: Entry, file: KotlinFile): boolean {
  return (
    entry.held.length > 0 || (entry.volatile && singleWrite(entry)) || calledLocked(entry, file)
  );
}

export function fieldLockingFindings(
  files: KotlinFile[],
  { finding, declaredIn = files }: RuleOptions,
): ReviewFinding[] {
  const view = classView(declaredIn);
  return files.flatMap((file) => {
    const writes = writesOf(file, view);
    const lockedAt = lockedWrites(writes);
    return writes
      .filter((entry) => lockedAt.has(fieldKey(entry)) && !isGuarded(entry, file))
      .map((entry) =>
        finding({
          rule: FIELD_LOCKING_RULE,
          file: file.file,
          line: entry.write.line,
          symbol: `${entry.klass.qualified}.${entry.write.target} in ${entry.member}`,
          message: message({
            member: entry.member,
            name: entry.write.target,
            locked: present(lockedAt.get(fieldKey(entry))),
          }),
        }),
      );
  });
}
