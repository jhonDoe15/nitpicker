import path from 'node:path';

const OPTIONAL_PARTS = /[()[\]|\\]/u;
const BRACES = /\{[^{}]*\}/gu;
const WILDCARDS = /[*?]+/u;
const PARENT = '..';

type Required = (value: string) => boolean;

function segmentLiterals(segment: string): readonly string[] {
  if (segment === '.') {
    return [];
  }
  return segment
    .split(WILDCARDS)
    .map((literal, index) => (index === 0 ? `/${literal}` : literal).toLowerCase())
    .filter((literal) => literal !== '' && literal !== '/');
}

function requiredLiterals(pattern: string): readonly string[] {
  let outside = pattern;
  while (outside.search(BRACES) !== -1) {
    outside = outside.replaceAll(BRACES, '*');
  }
  const segments = outside.split('/');
  const undecided = OPTIONAL_PARTS.test(outside) || outside.includes('{') || outside.includes('}');
  return undecided || segments.includes(PARENT) ? [] : segments.flatMap(segmentLiterals);
}

const known = new Map<string, Required>();

function requiredBy(pattern: string): Required {
  const found = known.get(pattern);
  if (found !== undefined) {
    return found;
  }
  const literals = requiredLiterals(pattern);
  const made = (value: string) => {
    const rooted = `/${value}`.toLowerCase();
    return literals.every((literal) => rooted.includes(literal));
  };
  known.set(pattern, made);
  return made;
}

export function matchesPathGlob(value: string, pattern: string): boolean {
  return requiredBy(pattern)(value) && path.posix.matchesGlob(value, pattern);
}
