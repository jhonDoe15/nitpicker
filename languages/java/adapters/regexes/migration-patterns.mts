import { javaOutline, type Member, type OutlineType } from '../../source/frames/java-members.mts';
import { blanked } from '../reporting/source-facts/java-model.mts';
import {
  annotationsOf,
  candidates,
  memberHeader,
  namesOf,
  typeHeader,
  type Names,
} from '../reporting/startup-state/java-type-names.mts';
import { namedTypeAt } from '../reporting/startup-state/deferred-code.mts';

type Migration = {
  readonly clean: string;
  readonly type: OutlineType;
  readonly entry: RegExp;
};

const FLYWAY = /\bmigrate\s*\(\s*(?:final\s+)?(?:[\w.]+\.)?(?:Context|Connection|JdbcTemplate)\s/u;
const LIQUIBASE = /\b(?:execute|generateStatements)\s*\(\s*(?:final\s+)?(?:[\w.]+\.)?Database\s/u;
const ENTRIES = new Map([
  ['org.flywaydb.core.api.migration.BaseJavaMigration', FLYWAY],
  ['org.flywaydb.core.api.migration.JavaMigration', FLYWAY],
  ['liquibase.change.custom.CustomTaskChange', LIQUIBASE],
  ['liquibase.change.custom.CustomSqlChange', LIQUIBASE],
]);
const MONGOCK = /@(?:io\.mongock\.api\.annotations\.)?Execution\b/u;
const CHANGE_UNIT = 'io.mongock.api.annotations.ChangeUnit';
const SUPERTYPES = /\b(?:extends|implements)\b([\s\S]*)$/u;
const NAME = /[\w$.]+/gu;
const NOT_COUNTED = /\\.|\[(?:\\.|[^\]\\])*\]/gu;
const UNBOUNDED = /[*+]|\{\d+,\}/gu;
const REPEATED_GROUP = /\)[*+{]/u;
const BACKREFERENCE = /\\[1-9]/u;
const MOST_UNBOUNDED = 2;

function entryOf(clean: string, names: Names, type: OutlineType): RegExp | undefined {
  const header = typeHeader(clean, type);
  if (annotationsOf(header, names).some(({ qualified }) => qualified.includes(CHANGE_UNIT))) {
    return MONGOCK;
  }
  const above = SUPERTYPES.exec(header)?.[1] ?? '';
  return [...above.matchAll(NAME)]
    .flatMap(([name]) => candidates(names, name))
    .map((qualified) => ENTRIES.get(qualified))
    .find((entry) => entry !== undefined);
}

function isEntry({ clean, entry }: Migration, member: Member): boolean {
  return member.kind === 'method' && !member.isStatic && entry.test(memberHeader(clean, member));
}

function holds(member: Member, offset: number): boolean {
  return member.start <= offset && offset <= Number(member.end);
}

function usersOf({ clean, type }: Migration, member: Member): (Member | undefined)[] {
  return [...clean.matchAll(NAME)]
    .filter(([name]) => name.split('.').includes(String(member.name)))
    .map(({ index }) => index)
    .filter((offset) => !holds(member, offset))
    .map((offset) => type.members.find((candidate) => holds(candidate, offset)));
}

function reachedFrom(migration: Migration, member: Member): (Member | undefined)[] {
  if (isEntry(migration, member)) {
    return [];
  }
  const isPrivate = /\bprivate\b/u.test(memberHeader(migration.clean, member));
  return isPrivate ? usersOf(migration, member) : [undefined];
}

function runsOnlyInMigration(migration: Migration, holder: Member): boolean {
  const pending = new Set<Member | undefined>([holder]);
  for (const member of pending) {
    if (member === undefined) {
      return false;
    }
    for (const user of reachedFrom(migration, member)) {
      pending.add(user);
    }
  }
  return true;
}

export function staysQuick(pattern: string): boolean {
  const repeats = [...pattern.replaceAll(NOT_COUNTED, '').matchAll(UNBOUNDED)];
  return (
    repeats.length <= MOST_UNBOUNDED &&
    !REPEATED_GROUP.test(pattern) &&
    !BACKREFERENCE.test(pattern)
  );
}

export function runsOnceInMigration(text: string, offset: number): boolean {
  if (!/flywaydb|liquibase|mongock/u.test(text)) {
    return false;
  }
  const clean = blanked(text);
  const names = namesOf(clean);
  const type = namedTypeAt(javaOutline(clean), offset);
  const member = type?.members.find((candidate) => holds(candidate, offset));
  const entry = type === undefined ? undefined : entryOf(clean, names, type);
  return (
    type !== undefined &&
    member !== undefined &&
    entry !== undefined &&
    runsOnlyInMigration({ clean, type, entry }, member)
  );
}
