import { blankLiterals } from '../../java-sources.mts';
import type { ProjectText } from '../../project-texts.mts';
import {
  PRIVATE,
  TYPE_HEADER,
  blockOf,
  declaredType,
  segmentsOf,
  type Block,
  type Segment,
} from '../../whole-build/public-declarations.mts';
import type { Declaration, WholeBuild } from '../../whole-build/whole-build.mts';
import {
  isNamedOutsideCode,
  mentions,
  namesIn,
  ownText,
  unnamed,
  type Texts,
} from '../named-anywhere.mts';
import { outersPutTogether, reachedThrough } from './outer-names.mts';

export type Nested = Declaration & {
  readonly binaryName: string;
  readonly outer: Declaration;
  readonly start: number;
};

type Open = { readonly block: Block; readonly path: readonly string[] };
type Edge = { readonly source: string; readonly target: string };

const TOP: Open = { block: 'top', path: [] };
const FOUND_THROUGH_OUTER =
  /\bget(?:Declared)?Classes\s*\(|\bget(?:PermittedSubclasses|NestMembers)\s*\(/u;
const GENERATED_FOR_OUTER = /Builder$|^(?:Fields|DefaultImpls)$/u;

function headerOf({ segment }: Segment, { block }: Open): RegExpExecArray | undefined {
  return segment.endsWith('{') && block !== 'body'
    ? (TYPE_HEADER.exec(segment) ?? undefined)
    : undefined;
}

function nestedIn(outer: Declaration): Nested[] {
  const text = blankLiterals(outer.source.text);
  const stack = [TOP];
  return segmentsOf(text).flatMap((part) => {
    const around = stack.at(-1) ?? TOP;
    const header = headerOf(part, around);
    const type = header === undefined ? undefined : declaredType(text, part, header);
    const path = type === undefined ? around.path : [...around.path, type.name];
    if (part.segment.endsWith('{')) {
      stack.push({ block: blockOf(header), path });
    } else if (part.segment.endsWith('}')) {
      stack.pop();
    }
    const isJudged =
      type !== undefined &&
      header !== undefined &&
      path.length > 1 &&
      path[0] === outer.simpleName &&
      !PRIVATE.test(part.segment.slice(0, header.index));
    if (!isJudged) {
      return [];
    }
    const inner = path.slice(1);
    return [
      {
        className: [outer.className, ...inner].join('.'),
        binaryName: [outer.className, ...inner].join('$'),
        packageName: outer.packageName,
        simpleName: type.name,
        source: outer.source,
        type,
        outer,
        start: part.index + header.index,
      },
    ];
  });
}

function outerOf(binaryName: string): string {
  return binaryName.split('$', 1).join('');
}

function usedNames(edges: readonly Edge[]): Set<string> {
  return new Set(
    edges
      .filter(({ source, target }) => target.includes('$') && outerOf(source) !== outerOf(target))
      .flatMap(({ target }) => {
        const parts = target.split('$');
        return parts.map((_, index) => parts.slice(0, index + 1).join('$'));
      }),
  );
}

function isNamedInCode(
  { files }: Texts,
  { simpleName, source }: Nested,
  outers: ReadonlySet<string>,
): boolean {
  return (files.get(simpleName) ?? []).some(
    ({ file, named }) => file !== source.file && namesIn(named).some((name) => outers.has(name)),
  );
}

function isNamedInOwnFile({ simpleName, source, start }: Nested): boolean {
  const code = blankLiterals(source.text);
  return mentions(code, simpleName) > mentions(ownText(code, start), simpleName);
}

function isInsideOther({ binaryName }: Nested, all: ReadonlySet<string>): boolean {
  const parts = binaryName.split('$');
  return parts.some((_, index) => index > 0 && all.has(parts.slice(0, index).join('$')));
}

export function nestedCandidates(build: WholeBuild, outers: readonly Declaration[]): Nested[] {
  const used = usedNames(
    build.projects.flatMap(({ mainEdges, testEdges }) => [...mainEdges, ...testEdges]),
  );
  return outers
    .flatMap(nestedIn)
    .filter(
      (nested) =>
        !(
          used.has(nested.binaryName) ||
          GENERATED_FOR_OUTER.test(nested.simpleName) ||
          isNamedInOwnFile(nested)
        ),
    );
}

export function unnamedNested(candidates: readonly Nested[], build: WholeBuild): Nested[] {
  const texts = build.texts();
  if (candidates.length === 0 || texts.some((text) => isReadThroughOuter(text))) {
    return [];
  }
  const outersOf = reachedThrough(texts);
  const putTogether = outersPutTogether(texts);
  function isNamed(named: Texts, nested: Nested): boolean {
    return (
      isNamedOutsideCode(named, nested) ||
      isNamedOutsideCode(named, nested.outer) ||
      putTogether.has(nested.outer.simpleName) ||
      isNamedInCode(named, nested, outersOf(nested.outer.simpleName))
    );
  }
  const left = unnamed(
    candidates.map((nested) => ({ nested, names: [nested.simpleName] })),
    { projectRoot: build.projectRoot, texts },
    (named, { nested }) => isNamed(named, nested),
  ).map(({ nested }) => nested);
  const names = new Set(left.map(({ binaryName }) => binaryName));
  return left.filter((nested) => !isInsideOther(nested, names));
}

function isReadThroughOuter({ code }: ProjectText): boolean {
  return code !== undefined && FOUND_THROUGH_OUTER.test(code);
}
