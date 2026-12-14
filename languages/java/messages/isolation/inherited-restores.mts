import { existsSync } from 'node:fs';
import path from 'node:path';
import {
  importsOf,
  packageOf,
  pathInside,
  readJavaSource,
} from '../../adapters/review-rules/java-sources.mts';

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

const GLOBAL_STATE_RULE = 'GlobalStateLeakInTest';

const MAX_ANCESTORS = 5;
const HELPER_DEPTH = 2;
const CALL = /\b([A-Z]\w*)\s*\.\s*([a-z]\w*)\s*\(/u;
const FIELD_WRITE = /\b([A-Z]\w*)\s*\.\s*(\w+)\s*=[^=]/u;
const EXTENDS = /\bclass\s+[A-Z]\w*\s*(?:<[^{]*?>)?\s*extends\s+([\w.]+)/u;
const AFTER_HOOK =
  /@(?:AfterEach|AfterAll|After|AfterClass|AfterMethod)\b(?:\([^)]{0,200}\))?[^;{]{0,300}?\b(\w+)\s*\([^)]{0,300}\)[^{;]{0,200}\{/gu;
const NAMED_HOOK =
  /\bvoid\s+(tearDown|afterEach|afterAll|afterTestExecution|cleanUp|cleanup)\s*\([^)]*\)[^{;]*\{/gu;
const PLAIN_CALL = /(?<![.\w])([a-z]\w*)\s*\(/gu;
const WILDCARD_IMPORT = /^\s*import\s+([\w.]+)\.\*\s*;/gmu;
const STATIC_CALL = /\b([A-Z]\w*)\s*\.\s*([a-z]\w*)\s*\(/gu;
const SYSTEM_PROPERTY = new Set(['setProperty', 'clearProperty', 'setProperties']);

function changeAt(text: string, line: number): Change | undefined {
  const written = text.split('\n')[line - 1] ?? '';
  const call = CALL.exec(written);
  if (call !== null) {
    return { type: call[1] ?? '', member: call[2] ?? '' };
  }
  const field = FIELD_WRITE.exec(written);
  return field === null ? undefined : { type: field[1] ?? '', member: field[2] ?? '' };
}

function bodyFrom(text: string, open: number): string {
  let depth = 0;
  for (let at = open; at < text.length; at += 1) {
    depth += text[at] === '{' ? 1 : 0;
    depth -= text[at] === '}' ? 1 : 0;
    if (depth === 0) {
      return text.slice(open, at + 1);
    }
  }
  return text.slice(open);
}

function methodBody(text: string, name: string): string | undefined {
  const declared = new RegExp(String.raw`\b${name}\s*\([^)]*\)[^{;()]*\{`, 'u').exec(text);
  return declared === null ? undefined : bodyFrom(text, declared.index + declared[0].length - 1);
}

function hookBodies(source: Source): Body[] {
  const { text } = source;
  return [...text.matchAll(AFTER_HOOK), ...text.matchAll(NAMED_HOOK)].map((match) => ({
    body: bodyFrom(text, match.index + match[0].length - 1),
    source,
  }));
}

function withHelpers(bodies: readonly Body[], chain: readonly Source[]): Body[] {
  const seen = new Set<string>();
  let level = [...bodies];
  const all = [...bodies];
  for (let depth = 0; depth < HELPER_DEPTH; depth += 1) {
    const names = level.flatMap(({ body }) =>
      [...body.matchAll(PLAIN_CALL)].map((match) => match[1] ?? ''),
    );
    level = [...new Set(names)]
      .filter((name) => !seen.has(name))
      .flatMap((name) => {
        seen.add(name);
        return chain.flatMap((source) => {
          const body = methodBody(source.text, name);
          return body === undefined ? [] : [{ body, source }];
        });
      });
    all.push(...level);
  }
  return all;
}

function setsAgain(body: string, { type, member }: Change): boolean {
  const members =
    type === 'System' && SYSTEM_PROPERTY.has(member) ? [...SYSTEM_PROPERTY] : [member];
  const same = members.some((name) =>
    new RegExp(String.raw`\b${type}\s*\.\s*${name}\s*(?:\(|=[^=])`, 'u').test(body),
  );
  const reset =
    type !== 'System' &&
    new RegExp(String.raw`\b${type}\s*\.\s*(?:reset|restore|clear)\w*\s*\(`, 'u').test(body);
  return same || reset;
}

function calledBodies({ body, source }: Body, locate: Locate): string[] {
  return [...body.matchAll(STATIC_CALL)].flatMap((match) => {
    const file = classFile(source, match[1] ?? '', locate);
    const text = file === undefined ? undefined : readJavaSource(file);
    const called = text === undefined ? undefined : methodBody(text, match[2] ?? '');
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
    ...[...source.text.matchAll(WILDCARD_IMPORT)].map((match) => `${match[1] ?? ''}.${first}`),
    [packageOf(source.text), first].filter(Boolean).join('.'),
    first,
  ];
  return owners
    .flatMap((owner) => [[owner, ...rest].join('.'), owner])
    .map((fqcn) => locate(fqcn))
    .find((file) => file !== undefined);
}

function ancestors(source: Source, locate: Locate): Source[] {
  const chain: Source[] = [];
  let current: Source | undefined = source;
  while (current !== undefined && chain.length < MAX_ANCESTORS) {
    const parent: string | undefined = EXTENDS.exec(current.text)?.[1];
    const file: string | undefined =
      parent === undefined ? undefined : classFile(current, parent, locate);
    const text: string | undefined = file === undefined ? undefined : readJavaSource(file);
    current = file === undefined || text === undefined ? undefined : { file, text };
    if (current !== undefined) {
      chain.push(current);
    }
  }
  return chain;
}

function locator(
  projectRoot: string,
  roots: readonly string[],
): (fqcn: string) => string | undefined {
  return (fqcn) =>
    roots
      .map((root) =>
        pathInside(projectRoot, path.posix.join(root, `${fqcn.replaceAll('.', '/')}.java`)),
      )
      .find((candidate) => existsSync(candidate));
}

function safelyRestored(finding: RestoreFinding, projectRoot: string, locate: Locate): boolean {
  try {
    return restoredInherited(finding, projectRoot, locate);
  } catch {
    return false;
  }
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
  if (
    projectRoot === undefined ||
    !findings.some((finding) => finding.rule === GLOBAL_STATE_RULE)
  ) {
    return findings;
  }
  const locate = locator(projectRoot, roots);
  return findings.filter(
    (finding) =>
      finding.tool !== 'pmd' ||
      finding.rule !== GLOBAL_STATE_RULE ||
      !safelyRestored(finding, projectRoot, locate),
  );
}
