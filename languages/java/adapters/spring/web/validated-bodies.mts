import { readFileSync } from 'node:fs';
import { escapeRegExp } from '../../../../../shared/paths/glob.mts';
import {
  blankComments,
  offsetOf,
  pathInside,
  sourceFilesUnder,
} from '../../review-rules/java-sources.mts';
import type { JavaFinding } from '../../typed/java-values.mts';

const RULE = 'TriStateBoolean';
const REQUIRED =
  /@\s*(?:(?:jakarta|javax)\.validation\.constraints\.)?NotNull\b(?!\s*\([^)]*\bgroups\b)/u;
const CONSTRAINTS = /^\s*import\s+(?:jakarta|javax)\.validation\./mu;
const TYPES = /\b(class|record)\s+(\w+)/gu;
const ANNOTATION = String.raw`@\s*[\w.]+(?![\w.])(?:\s*\((?:[^()]|\([^()]*\))*\))?`;
const ANNOTATIONS = new RegExp(ANNOTATION, 'gu');
const PARAMETER = new RegExp(
  String.raw`((?:(?:${ANNOTATION}|\bfinal\b)\s*)+)([\w.]+(?:\s*<[^()]*?>)?(?:\[\])?)\s+\w+\s*(?=[,)])`,
  'gu',
);
const REQUEST_BODY = /\bRequestBody\b/u;
const CASCADES = /@(?:[\w.]*\.)?(?:Valid\b|Validated\b(?!\s*\())/u;
const ENTRY_POINTS =
  /@(?:[\w.]*\.)?(?:\w*Controller\b|\w*Listener\b|MessageMapping\b|FeignClient\b)/u;
const FIELD =
  /^\s*(?:(?:private|protected|public|final|transient)\s+)*Boolean\s+\w+\s*(?:=[^(),]*|;\s*)?$/u;

type Bodies = { readonly sources: readonly string[] };

type TypeSpan = { readonly kind: string; readonly name: string; readonly end: number };

function closing(text: string, open: number, [up, down]: readonly [string, string]): number {
  let depth = 0;
  for (const index of Array.from({ length: text.length - open }, (_, at) => open + at)) {
    depth += Number(text[index] === up) - Number(text[index] === down);
    if (depth === 0) {
      return index;
    }
  }
  return text.length;
}

function enclosingType(text: string, offset: number): TypeSpan | undefined {
  return [...text.matchAll(TYPES)]
    .map(({ index, 1: kind = '', 2: name = '' }) => {
      const open = text.indexOf('{', index);
      return { kind, name, start: index, end: closing(text, open, ['{', '}']) };
    })
    .findLast(({ start, end }) => start < offset && offset < end);
}

function requiredRecord(text: string, line: number): string | undefined {
  const offset = offsetOf(text, { line });
  const next = offsetOf(text, { line: line + 1 });
  for (const { index, 1: kind, 2: name = '' } of text.matchAll(TYPES)) {
    const open = text.indexOf('(', index);
    const close = closing(text, open, ['(', ')']);
    if (kind !== 'record' || index >= next || close < offset) {
      continue;
    }
    const components = text.slice(open + 1, close).split(/,(?![^()<>]*[)>])/u);
    const booleans = components.filter((part) => /\bBoolean\s+\w+\s*$/u.test(part));
    return booleans.every((part) => REQUIRED.test(part)) ? name : undefined;
  }
  return undefined;
}

function requiredField(text: string, line: number): string | undefined {
  const offset = offsetOf(text, { line });
  const end = text.indexOf(';', offset);
  const before = text.slice(0, offset);
  const start = Math.max(before.lastIndexOf(';'), before.lastIndexOf('{'), before.lastIndexOf('}'));
  const declaration = text.slice(start + 1, end < 0 ? text.length : end);
  if (!(REQUIRED.test(declaration) && FIELD.test(declaration.replaceAll(ANNOTATIONS, ' ')))) {
    return undefined;
  }
  return enclosingType(text, offset)?.name;
}

function requiredOwner(text: string, line: number): string | undefined {
  return CONSTRAINTS.test(text)
    ? (requiredRecord(text, line) ?? requiredField(text, line))
    : undefined;
}

function isValidatedBody(annotations: string, declared: string, type: string): boolean {
  const named = new RegExp(String.raw`(?:^|\.)${escapeRegExp(type)}$`, 'u');
  return REQUEST_BODY.test(annotations) && CASCADES.test(annotations) && named.test(declared);
}

function otherUses(text: string, type: string): string {
  const rest = text
    .replaceAll(PARAMETER, (whole, annotations: string, declared: string) =>
      isValidatedBody(annotations, declared, type) ? ' ' : whole,
    )
    .replaceAll(/^\s*(?:package|import)\b.*$/gmu, ' ')
    .replaceAll(new RegExp(String.raw`\b(?:class|record)\s+${escapeRegExp(type)}\b`, 'gu'), ' ');
  if (ENTRY_POINTS.test(text)) {
    return rest;
  }
  const passedOn = new RegExp(
    String.raw`(?<!\brecord\s+\w+\s*\([^()]*)(?<=[(,]\s*(?:final\s+)?)\b${escapeRegExp(type)}(?=\s+\w+\s*[,)])`,
    'gu',
  );
  return rest.replaceAll(passedOn, ' ');
}

function onlyValidatedBodies({ sources }: Bodies, type: string): boolean {
  const validated = sources.some((text) =>
    [...text.matchAll(PARAMETER)].some(([, annotations = '', declared = '']) =>
      isValidatedBody(annotations, declared, type),
    ),
  );
  const mentioned = new RegExp(String.raw`\b${escapeRegExp(type)}\b`, 'u');
  return validated && !sources.some((text) => mentioned.test(otherUses(text, type)));
}

export function withoutValidatedBodies<T extends JavaFinding>(
  findings: T[],
  { projectRoot, roots }: { readonly projectRoot: string; readonly roots: readonly string[] },
): T[] {
  let bodies: Bodies | undefined;
  return findings.filter((finding) => {
    if (finding.tool !== 'pmd' || finding.rule !== RULE || !finding.path.endsWith('.java')) {
      return true;
    }
    const text = blankComments(readFileSync(pathInside(projectRoot, finding.path), 'utf8'));
    const owner = requiredOwner(text, finding.location?.line ?? 1);
    if (owner === undefined) {
      return true;
    }
    bodies ??= {
      sources: [...new Set(roots)]
        .flatMap((root) => sourceFilesUnder(pathInside(projectRoot, root), ['.java', '.kt']))
        .map((file) => blankComments(readFileSync(file, 'utf8'))),
    };
    return !onlyValidatedBodies(bodies, owner);
  });
}
