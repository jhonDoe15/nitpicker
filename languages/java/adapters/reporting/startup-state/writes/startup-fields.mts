import type { Member, OutlineType } from '../../../../source/frames/java-members.mts';
import { isPlainCollection } from '../../source-facts/collection-uses.mts';
import { offsetOfLine } from '../../source-facts/java-model.mts';
import {
  annotationsOf,
  bodyStart,
  declaresSeveral,
  lombokTouches,
  type Names,
} from '../java-type-names.mts';

type JavaFile = {
  readonly clean: string;
  readonly names: Names;
  readonly types: readonly OutlineType[];
};

export const INERT: ReadonlySet<string> = new Set(['SuppressWarnings', 'Deprecated']);

export function firstCode(clean: string, line: number): number {
  const start = offsetOfLine(clean, line);
  const found = clean.slice(start).search(/\S/u);
  return found === -1 ? start : start + found;
}

export function fieldOffset(
  facts: JavaFile,
  line: number,
  column: number | undefined,
): number | undefined {
  const start = offsetOfLine(facts.clean, line);
  if (column !== undefined) {
    return start + column - 1;
  }
  const end = facts.clean.indexOf('\n', start);
  const starting = facts.types
    .flatMap((type) => type.members.filter((member) => member.kind === 'field'))
    .map((field) => field.start + Math.max(0, facts.clean.slice(field.start).search(/\S/u)))
    .filter((at) => at >= start && (end === -1 || at < end));
  return starting.length > 1 ? undefined : firstCode(facts.clean, line);
}

export function isPlainPrivateField(
  { facts, type, field }: { facts: JavaFile; type: OutlineType; field: Member },
  header: string,
): boolean {
  return (
    /\bprivate\b/u.test(header) &&
    !declaresSeveral(facts.clean, field) &&
    isPlainCollection(facts.clean.slice(bodyStart(facts.clean, field), field.end)) &&
    annotationsOf(header, facts.names).every((annotation) => INERT.has(annotation.simple)) &&
    !lombokTouches(facts.clean, facts.names, type)
  );
}
