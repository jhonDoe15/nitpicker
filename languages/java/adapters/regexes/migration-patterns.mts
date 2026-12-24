import { javaOutline, type Member, type OutlineType } from '../../source/frames/java-members.mts';
import { blanked } from '../reporting/source-facts/java-model.mts';
import {
  annotationsOf,
  memberHeader,
  namesOf,
  typeHeader,
  type Names,
} from '../reporting/startup-state/java-type-names.mts';
import { namedTypeAt } from '../reporting/startup-state/deferred-code.mts';

const MIGRATION_TYPES = new Set([
  'org.flywaydb.core.api.migration.BaseJavaMigration',
  'org.flywaydb.core.api.migration.JavaMigration',
  'liquibase.change.custom.CustomTaskChange',
  'liquibase.change.custom.CustomSqlChange',
]);
const CHANGE_UNIT = 'io.mongock.api.annotations.ChangeUnit';
const MIGRATING = new Set(['migrate', 'execute', 'generateStatements']);
const SUPERTYPES = /\b(?:extends|implements)\b([\s\S]*)$/u;
const TYPE_NAME = /[\w$.]+/gu;

function qualifiedNames(written: string, names: Names): string[] {
  const imported = names.imports.get(written);
  return imported === undefined
    ? [written, ...names.wildcards.map((prefix) => `${prefix}.${written}`)]
    : [imported];
}

function isMigration(clean: string, type: OutlineType): boolean {
  const names = namesOf(clean);
  const header = typeHeader(clean, type);
  const above = SUPERTYPES.exec(header)?.[1] ?? '';
  return (
    [...above.matchAll(TYPE_NAME)].some(([name]) =>
      qualifiedNames(name, names).some((qualified) => MIGRATION_TYPES.has(qualified)),
    ) ||
    annotationsOf(header, names).some((annotation) => annotation.qualified.includes(CHANGE_UNIT))
  );
}

function isOutOfReach(clean: string, member: Member): boolean {
  return (
    /\bprivate\b/u.test(memberHeader(clean, member)) ||
    (member.kind === 'method' && !member.isStatic && MIGRATING.has(String(member.name)))
  );
}

export function runsOnceInMigration(text: string, offset: number): boolean {
  if (!/flywaydb|liquibase|mongock/u.test(text)) {
    return false;
  }
  const clean = blanked(text);
  const type = namedTypeAt(javaOutline(clean), offset);
  const member = type?.members.find((at) => at.start <= offset && offset <= Number(at.end));
  return (
    type !== undefined &&
    member !== undefined &&
    isMigration(clean, type) &&
    isOutOfReach(clean, member)
  );
}
