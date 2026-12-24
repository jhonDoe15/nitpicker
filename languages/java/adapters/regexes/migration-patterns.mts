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
  readonly names: Names;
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
const CHANGE_UNIT = 'io.mongock.api.annotations.ChangeUnit';
const EXECUTION = 'io.mongock.api.annotations.Execution';
const SUPERTYPES = /\b(?:extends|implements)\b([\s\S]*)$/u;
const NAME = /[\w$.]+/gu;
const NOT_COUNTED = /\\.|\[(?:\\.|[^\]\\])*\]/gu;
const UNBOUNDED = /[*+]|\{\d+,\}/gu;
const REPEATED_GROUP = /\)[*+{]/u;
const BACKREFERENCE = /\\[1-9]/u;
const MOST_UNBOUNDED = 2;
const NEVER = /(?!)/u;

function entryOf(clean: string, names: Names, type: OutlineType): RegExp | undefined {
  const header = typeHeader(clean, type);
  if (annotationsOf(header, names).some(({ qualified }) => qualified.includes(CHANGE_UNIT))) {
    return NEVER;
  }
  const above = SUPERTYPES.exec(header)?.[1] ?? '';
  return [...above.matchAll(NAME)]
    .flatMap(([name]) => candidates(names, name))
    .map((qualified) => ENTRIES.get(qualified))
    .find((entry) => entry !== undefined);
}

function isEntry({ clean, names, entry }: Migration, member: Member): boolean {
  const header = memberHeader(clean, member);
  return (
    member.kind === 'method' &&
    !member.isStatic &&
    (entry.test(header) ||
      annotationsOf(header, names).some(({ qualified }) => qualified.includes(EXECUTION)))
  );
}

function holds(member: Member, offset: number): boolean {
  return member.start <= offset && offset <= Number(member.end);
}

function runsOnlyInMigration(
  migration: Migration,
  member: Member,
  seen: ReadonlySet<Member> = new Set(),
): boolean {
  if (seen.has(member) || isEntry(migration, member)) {
    return true;
  }
  const { clean, type } = migration;
  if (!/\bprivate\b/u.test(memberHeader(clean, member))) {
    return false;
  }
  const users = [...clean.matchAll(NAME)]
    .filter(([name]) => name.split('.').includes(String(member.name)))
    .map(({ index }) => index)
    .filter((offset) => !holds(member, offset))
    .map((offset) => type.members.find((candidate) => holds(candidate, offset)));
  return users.every(
    (user) =>
      user !== undefined && runsOnlyInMigration(migration, user, new Set([...seen, member])),
  );
}

export function staysQuick(pattern: string): boolean {
  const repeats = pattern.replaceAll(NOT_COUNTED, '').match(UNBOUNDED) ?? [];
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
    runsOnlyInMigration({ clean, names, type, entry }, member)
  );
}
