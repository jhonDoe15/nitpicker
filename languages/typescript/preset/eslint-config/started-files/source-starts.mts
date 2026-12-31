import path from 'node:path';
import { CODE_FILE } from '../../../../../shared/patterns/file-patterns.mts';
import { IDENTIFIER_WORDS } from '../../../../../shared/patterns/text-patterns.mts';
import { scrubSource } from '../../../../../shared/started-files/scrub-source.mts';
import { textOf } from '../../../../../shared/values/readers.mts';

type Launch = { moduleRelative: string[]; projectRelative: string[] };

const SHEBANG = /^#!.*\b(?:node|nodejs|tsx|ts-node|bun|deno)\b/u;
const MAIN_GUARD = [
  /\bimport\.meta\.main\b/u,
  /\brequire\.main\s*===?\s*module\b/u,
  /\bprocess\.argv\[1\]\s*===?\s*(?:(?:[\w$]+\.)?fileURLToPath\(\s*)?import\.meta\.(?:url|filename)\b/u,
  /\bimport\.meta\.(?:url|filename)\b[^\n]*===?\s*(?:(?:[\w$]+\.)?pathToFileURL\(\s*)?process\.argv\[1\]/u,
];
export const STARTING_WORDS = {
  words: ['#!', 'import.meta', 'require.main', 'Worker', 'fork', 'spawn', 'execFile'],
  anyCase: false,
};
const GUARD_HINT = /\bimport\.meta\b|\brequire\.main\b/u;
const LAUNCH_HINT = /\b(?:Worker|fork|spawn|spawnSync|execFile|execFileSync)\b/u;
const LAUNCH_CALL = /\b(?:new\s+Worker|fork|spawn|spawnSync|execFile|execFileSync)\s*\(/gu;
const URL_LITERAL = /new\s+URL\(\s*(['"])([^'"]+)\1\s*,\s*import\.meta\.url/gu;
const JOINED_LITERAL =
  /\b(?:join|resolve)\(\s*(?:import\.meta\.dirname|__dirname)\s*,\s*((?:(['"])[^'"]+\2\s*(?:,\s*)?)+)\)/gu;
const STRING_LITERAL = /(['"])([^'"\n]+)\1/gu;
const BINDING = /\b(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=\s*([^;]{0,300});/gu;
const SPAWNED_BINARY = /\b(?:spawn|spawnSync|execFile|execFileSync)\b/u;
const NODE_BINARY = /process\.execPath|['"]node['"]/u;
const LOOKAHEAD = 400;
const COMPILED_EXTENSIONS: Readonly<Record<string, string>> = {
  '.mjs': '.mts',
  '.js': '.ts',
  '.cjs': '.cts',
  '.jsx': '.tsx',
};

function callArguments(text: string, start: number): string {
  const window = text.slice(start, start + LOOKAHEAD);
  let depth = 0;
  for (const [offset, character] of window.split('').entries()) {
    depth += character === '(' ? 1 : 0;
    depth -= character === ')' ? 1 : 0;
    if (depth === 0) {
      return window.slice(0, offset);
    }
  }
  return window;
}

function moduleRelative(text: string): string[] {
  const urls = [...text.matchAll(URL_LITERAL)].map(([, , literal]) => textOf(literal));
  const joined = [...text.matchAll(JOINED_LITERAL)].map(([, literals]) =>
    [...textOf(literals).matchAll(STRING_LITERAL)]
      .map(([, , literal]) => textOf(literal))
      .join('/'),
  );
  return [...urls, ...joined].filter((literal) => CODE_FILE.test(literal));
}

function launchRelative(text: string): Launch {
  const own = new Set(moduleRelative(text));
  const plain = [...text.matchAll(STRING_LITERAL)].map(([, , literal]) => textOf(literal));
  return {
    moduleRelative: [...own],
    projectRelative: plain.filter((literal) => CODE_FILE.test(literal) && !own.has(literal)),
  };
}

function bindingsOf(code: string): Map<string, Launch> {
  return new Map(
    [...code.matchAll(BINDING)].map(
      ([, name, value]) => [textOf(name), launchRelative(textOf(value))] as const,
    ),
  );
}

function sourceVariants(file: string): string[] {
  const extension = path.posix.extname(file);
  const converted = COMPILED_EXTENSIONS[extension];
  return converted === undefined
    ? [file]
    : [file, `${file.slice(0, -extension.length)}${converted}`];
}

function launchedFrom(file: string, code: string): string[] {
  const directory = path.posix.dirname(file);
  const bindings = bindingsOf(code);
  const launches = [...code.matchAll(LAUNCH_CALL)]
    .map((match) => ({ match, text: callArguments(code, match.index + match[0].length - 1) }))
    .filter(({ match, text }) => !SPAWNED_BINARY.test(match[0]) || NODE_BINARY.test(text))
    .flatMap(({ text }) => [
      launchRelative(text),
      ...[...text.matchAll(IDENTIFIER_WORDS)].flatMap(([name]) => bindings.get(name) ?? []),
    ]);
  return launches.flatMap(({ moduleRelative: own, projectRelative }) =>
    [...own.map((literal) => path.posix.join(directory, literal)), ...projectRelative].flatMap(
      (candidate) => sourceVariants(path.posix.normalize(candidate)),
    ),
  );
}

function startsItself(text: string): boolean {
  if (SHEBANG.test(text)) {
    return true;
  }
  const guarded = GUARD_HINT.test(text) ? scrubSource(text, { keepStrings: false }) : '';
  return MAIN_GUARD.some((pattern) => pattern.test(guarded));
}

export function filesStartedBySource(file: string, text: string): string[] {
  return [
    ...(startsItself(text) ? [file] : []),
    ...(LAUNCH_HINT.test(text) ? launchedFrom(file, scrubSource(text, { keepStrings: true })) : []),
  ];
}
