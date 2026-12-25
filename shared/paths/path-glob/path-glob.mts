import path from 'node:path';
import { memoized } from '../../values/caching/memoized.mts';

const OPTIONAL_PARTS = /[()[\]|\\]/u;
const BRACES = /\{[^{}]*\}/gu;
const WILDCARDS = /[*?]+/u;
const DOT_PART = /(?:^|[/,{}])\.+(?:$|[/,{}])/u;

type Required = (value: string) => boolean;

function segmentLiterals(segment: string): readonly string[] {
  return segment
    .split(WILDCARDS)
    .map((literal, index) => (index === 0 ? `/${literal}` : literal).toUpperCase())
    .filter((literal) => literal !== '' && literal !== '/');
}

function requiredLiterals(pattern: string): readonly string[] {
  const outside = pattern.replaceAll(BRACES, '*');
  const undecided =
    DOT_PART.test(pattern) ||
    OPTIONAL_PARTS.test(outside) ||
    outside.includes('{') ||
    outside.includes('}');
  return undecided ? [] : outside.split('/').flatMap(segmentLiterals);
}

const requiredBy = memoized((pattern: string): Required => {
  const literals = requiredLiterals(pattern);
  return (value) => {
    const rooted = `/${value}`.toUpperCase();
    return literals.every((literal) => rooted.includes(literal));
  };
});

export function matchesPathGlob(value: string, pattern: string): boolean {
  return requiredBy(pattern)(value) && path.posix.matchesGlob(value, pattern);
}
