import {
  importsOf,
  packageOf,
  pathInside,
  readJavaSource,
} from '../../adapters/review-rules/java-sources.mts';
import { escapeRegExp } from '../../../../shared/paths/glob.mts';
import { sourceFileOf, sourceLocator } from '../../adapters/source-locator/source-locator.mts';
import { dropClearedPmdFindings } from './cleared-findings.mts';

type RestoreFinding = {
  readonly tool: string;
  readonly rule: string;
  readonly path: string;
  readonly location?: { readonly line?: number } | undefined;
};
type Change = { readonly type: string; readonly member: string };
type Source = { readonly file: string; readonly text: string };
type Body = { readonly body: string; readonly source: Source };
type Locate = (fqcn: string) => string | undefined;
type Restored = { readonly restored: boolean } | { readonly kind: 'unreadable' };

const GLOBAL_STATE_RULE = 'GlobalStateLeakInTest';

const MAX_ANCESTORS = 5;
const HELPER_DEPTH = 2;
const CALL = /\b([A-Z]\w*)\s*\.\s*([a-z]\w*)\s*\(/u;
const FIELD_WRITE = /\b([A-Z]\w*)\s*\.\s*(\w+)\s*=[^=]/u;
const EXTENDS = /\bclass\s+[A-Z]\w*\s*(?:<[^{]*?>\s*)?extends\s+([\w.]+)/u;
const AFTER_ANNOTATION =
  /@(?:AfterEach|AfterAll|After|AfterClass|AfterMethod)\b(?:\([^)]{0,200}\))?/u;
const HOOK_DECLARATION = /[^;{]{0,300}?\b(\w+)\s*\([^)]{0,300}\)[^{;]{0,200}\{/u;
const AFTER_HOOK = new RegExp(AFTER_ANNOTATION.source + HOOK_DECLARATION.source, 'gu');
const NAMED_HOOK =
  /\bvoid\s+(tearDown|afterEach|afterAll|afterTestExecution|cleanUp|cleanup)\s*\([^)]*\)[^{;]*\{/gu;
const PLAIN_CALL = /(?<![.\w])([a-z]\w*)\s*\(/gu;
const WILDCARD_IMPORT = /^\s*import\s+([\w.]+)\.\*\s*;/gmu;
const STATIC_CALL = /\b([A-Z]\w*)\s*\.\s*([a-z]\w*)\s*\(/gu;
const SYSTEM_PROPERTY = new Set(['setProperty', 'clearProperty', 'setProperties']);

function changeAt(text: string, line: number): Change | undefined {
  const written = text.split('\n')[line - 1] ?? '';
  const [, type, member] = CALL.exec(written) ?? FIELD_WRITE.exec(written) ?? [];
  return type === undefined || member === undefined ? undefined : { type, member };
}

function bodyFrom(text: string, open: number): string {
  let depth = 0;
  let end = open;
  for (const character of text.slice(open)) {
    depth += character === '{' ? 1 : 0;
    depth -= character === '}' ? 1 : 0;
    end += character.length;
    if (depth === 0) {
      return text.slice(open, end);
    }
  }
  return text.slice(open);
}

function methodBody(text: string, name: string): string | undefined {
  const declared = new RegExp(String.raw`\b${escapeRegExp(name)}\s*\([^)]*\)[^{;()]*\{`, 'u').exec(
    text,
  );
  return declared === null ? undefined : bodyFrom(text, declared.index + declared[0].length - 1);
}

function hookBodies(source: Source): Body[] {
  const { text } = source;
  return [...text.matchAll(AFTER_HOOK), ...text.matchAll(NAMED_HOOK)].map((match) => ({
    body: bodyFrom(text, match.index + match[0].length - 1),
    source,
  }));
}

function calledHelpers(
  bodies: readonly Body[],
  chain: readonly Source[],
  seen: Set<string>,
): Body[] {
  const names = bodies.flatMap(({ body }) =>
    [...body.matchAll(PLAIN_CALL)].map(([, name = '']) => name),
  );
  return [...new Set(names)]
    .filter((name) => !seen.has(name))
    .flatMap((name) => {
      seen.add(name);
      return chain.flatMap((source) => {
        const body = methodBody(source.text, name);
        return body === undefined ? [] : [{ body, source }];
      });
    });
}

function withHelpers(hooks: readonly Body[], chain: readonly Source[]): Body[] {
  const seen = new Set<string>();
  const levels: Body[][] = [[...hooks]];
  for (const level of levels) {
    if (levels.length <= HELPER_DEPTH) {
      levels.push(calledHelpers(level, chain, seen));
    }
  }
  return levels.flat();
}

function setsAgain(body: string, { type, member }: Change): boolean {
  const members =
    type === 'System' && SYSTEM_PROPERTY.has(member) ? [...SYSTEM_PROPERTY] : [member];
  const owner = escapeRegExp(type);
  const same = members.some((name) =>
    new RegExp(String.raw`\b${owner}\s*\.\s*${escapeRegExp(name)}\s*(?:\(|=[^=])`, 'u').test(body),
  );
  const reset =
    type !== 'System' &&
    new RegExp(String.raw`\b${owner}\s*\.\s*(?:reset|restore|clear)\w*\s*\(`, 'u').test(body);
  return same || reset;
}

function calledBodies({ body, source }: Body, locate: Locate): string[] {
  return [...body.matchAll(STATIC_CALL)].flatMap(([, owner = '', method = '']) => {
    const file = classFile(source, owner, locate);
    const text = file === undefined ? undefined : readJavaSource(file);
    const called = text === undefined ? undefined : methodBody(text, method);
    return called === undefined ? [] : [called];
  });
}

function restores(found: Body, change: Change, locate: Locate): boolean {
  return (
    setsAgain(found.body, change) ||
    calledBodies(found, locate).some((called) => setsAgain(called, change))
  );
}

function classFile(source: Source, name: string, locate: Locate): string | undefined {
  const [first = name, ...rest] = name.split('.');
  const imports = importsOf(source.text);
  const owners = [
    ...imports.filter((written) => written.endsWith(`.${first}`)),
    ...[...source.text.matchAll(WILDCARD_IMPORT)].map(([, owner = '']) => `${owner}.${first}`),
    [packageOf(source.text), first].filter(Boolean).join('.'),
    first,
  ];
  return owners
    .flatMap((owner) => [[owner, ...rest].join('.'), owner])
    .map((fqcn) => locate(fqcn))
    .find((file) => file !== undefined);
}

function parentOf(source: Source, locate: Locate): Source | undefined {
  const parent = EXTENDS.exec(source.text)?.[1];
  const file = parent === undefined ? undefined : classFile(source, parent, locate);
  const text = file === undefined ? undefined : readJavaSource(file);
  return file === undefined || text === undefined ? undefined : { file, text };
}

function ancestors(source: Source, locate: Locate): Source[] {
  const chain = [source];
  for (const current of chain) {
    const parent = chain.length > MAX_ANCESTORS ? undefined : parentOf(current, locate);
    if (parent !== undefined) {
      chain.push(parent);
    }
  }
  return chain.slice(1);
}

function locator(
  projectRoot: string,
  roots: readonly string[],
): (fqcn: string) => string | undefined {
  const locate = sourceLocator(projectRoot, roots);
  return (fqcn) => {
    const file = sourceFileOf(locate, fqcn, undefined);
    return file?.endsWith('.java') === true ? pathInside(projectRoot, file) : undefined;
  };
}

function restoredOrUnreadable(
  finding: RestoreFinding,
  projectRoot: string,
  locate: Locate,
): Restored {
  try {
    return { restored: restoredInherited(finding, projectRoot, locate) };
  } catch {
    return { kind: 'unreadable' };
  }
}

function safelyRestored(finding: RestoreFinding, projectRoot: string, locate: Locate): boolean {
  const verdict = restoredOrUnreadable(finding, projectRoot, locate);
  return 'restored' in verdict && verdict.restored;
}

function restoredInherited(finding: RestoreFinding, projectRoot: string, locate: Locate): boolean {
  const file = pathInside(projectRoot, finding.path);
  const text = readJavaSource(file);
  const change = text === undefined ? undefined : changeAt(text, finding.location?.line ?? 0);
  if (text === undefined || change === undefined) {
    return false;
  }
  const chain = ancestors({ file, text }, locate);
  const hooks = chain.flatMap((ancestor) => hookBodies(ancestor));
  return withHelpers(hooks, chain).some((body) => restores(body, change, locate));
}

export function dropRestoredBySuperclass<Finding extends RestoreFinding>(
  findings: Finding[],
  { projectRoot, roots = [] }: { projectRoot: string | undefined; roots?: readonly string[] },
): Finding[] {
  return dropClearedPmdFindings(findings, {
    rule: GLOBAL_STATE_RULE,
    projectRoot,
    clearedIn: (root) => {
      const locate = locator(root, roots);
      return (finding) => safelyRestored(finding, root, locate);
    },
  });
}
