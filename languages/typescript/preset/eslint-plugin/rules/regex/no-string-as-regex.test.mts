import { ruleModule, typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-string-as-regex.mts';
import { typedRegexProject } from './test-support/typed-project.mts';

const { tester, typed, typedJs } = typedRegexProject('nitpicker-string-regex-');

function stringPattern(method: string) {
  return [{ messageId: 'stringPattern', data: { method } }];
}

function unescaped(value: string) {
  return [{ messageId: 'unescapedValue', data: { value } }];
}

tester.run('no-string-as-regex', rule, {
  valid: [
    'export function has(text: string) { return text.match(/a.b/); }',
    'export function has(text: string, pattern: RegExp) { return text.search(pattern); }',
    'export function has(text: string, pattern: string) { return text.includes(pattern); }',
    'export function find(text: string, pattern: string) { return [...text.matchAll(new RegExp(pattern, "g"))]; }',
    'export function has(text: string, pattern: string | RegExp) { return text.match(pattern); }',
    'export function has(items: { match(value: string): boolean }, value: string) { return items.match(value); }',
    'export function all(name: string) { return [`^${name}`].map((p) => { p = "^a"; return new RegExp(p); }); }',
    'export function all(text: string) { return ["a+", "b"].map((pattern) => new RegExp(pattern).test(text)); }',
    'const PREFIX = "api";\nexport function all() { return [`^${PREFIX}`].map((pattern) => new RegExp(pattern)); }',
    'export function all(patterns: string[]) { return patterns.map((pattern) => new RegExp(pattern)); }',
    'export function all(name: string) { return [`^${name}`].reduce((pattern) => new RegExp(pattern).source); }',
    'const PREFIX = "api";\nexport function route() { return new RegExp(`^/${PREFIX}/`); }',
    'export function route(name: string) { return new RegExp(`^/${escapeRegExp(name)}/`); }\ndeclare function escapeRegExp(value: string): string;',
    'export function route(name: string) { return new RegExp("^/" + lodash.escapeRegExp(name) + "/"); }\ndeclare const lodash: { escapeRegExp(value: string): string };',
    'export function anchored(pattern: RegExp) { return new RegExp(`^(?:${pattern.source})$`, pattern.flags); }',
    'export function repeat(count: number) { return new RegExp(`^\\\\d{${count}}$`); }',
    "export function route(kind: 'user' | 'team') { return new RegExp(`^/${kind}/\\\\d+$`); }",
    'export function compile(pattern: string) { return new RegExp(pattern, "u"); }',
    'const NAMES = ["a.b", "c"].join("|");\nexport function names() { return new RegExp(`^(?:${NAMES})$`); }',
    'const WORDS = ["a", "b"];\nexport function words() { return WORDS.map((word) => new RegExp(`^${word}$`)); }',
    'const WORDS = ["a", "b"];\nexport function words() { return new RegExp(`^(?:${WORDS.join("|")})$`); }',
    'export function words(names: string[]) { const pattern = names.map(escapeRegExp).join("|"); return new RegExp(`^(?:${pattern})$`); }\ndeclare function escapeRegExp(value: string): string;',
    'export function route() { const name = load(); return new RegExp(`^/${name}/`); }\ndeclare function load(): string;',
    'export function compile(left: string, right: string) { return new RegExp(left + right); }',
    'export function compile() { const pattern = load(); return new RegExp(pattern); }\ndeclare function load(): string;',
    'export function compile() { return new RegExp(missing); }',
    'import { pattern } from "./patterns";\nexport function compile() { return new RegExp(pattern); }',
    'export function route(name: string) { return new RegExp(`^${RegExp.escape(name)}$`); }\ndeclare global { interface RegExpConstructor { escape(value: string): string } }',
    "export function route(name: string) { return new RegExp(`^${name.replace(/[.*+?^${}()|[\\]\\\\]/g, '\\\\$&')}$`); }",
    'export function route(name: string, upper: boolean) { return new RegExp(`^${upper ? "A" : "b"}$`); }',
    typedJs('export function route(name) { return new RegExp(`^/${name}/`); }'),
    typedJs('export function has(text, pattern) { return text.match(pattern); }'),
    'export function host() { return new RegExp(`^${String(globalThis)}$`); }',
    'export function loop() { var first: string = second; var second: string = first; return new RegExp(`^${first}$`); }',
    'export function later() { let name: string; name = load(); return new RegExp(`^${name}$`); }\ndeclare function load(): string;',
  ].map((code) => (typeof code === 'string' ? typed(code) : code)),
  invalid: [
    typed(
      'export function route(name: string, upper: boolean) { return new RegExp(`^${upper ? name : "b"}$`); }',
      unescaped('upper ? name : "b"'),
    ),
    typed(
      'export function route(name: string) { return new RegExp(`^${builders[0](name)}$`); }\ndeclare const builders: ((value: string) => string)[];',
      unescaped('builders[0](name)'),
    ),
    typed(
      'export function route(name: string) { return new RegExp(`^${describe({ kind: name })}$`); }\ndeclare function describe(value: object): string;',
      unescaped('describe({ kind: name })'),
    ),
    typed(
      'export function keys(input: Record<string, number>) { for (const key in input) { return new RegExp(`^${key}$`); } return undefined; }',
      unescaped('key'),
    ),
    typed(
      'export function has(text: string) { return text.match("a.b"); }',
      stringPattern('match'),
    ),
    typed(
      'export function has(text: string, needle: string) { return text.search(needle) !== -1; }',
      stringPattern('search'),
    ),
    typed(
      'export function all(text: string, needle: string) { return [...text.matchAll(needle)]; }',
      stringPattern('matchAll'),
    ),
    typed(
      "export function has(text: string, needle: 'a.b' | 'c') { return text.match(needle); }",
      stringPattern('match'),
    ),
    typed(
      'export function route(name: string) { return new RegExp(`^/${name}/`); }',
      unescaped('name'),
    ),
    typed(
      'export function route(name: string) { return RegExp("^/" + name + "/", "u"); }',
      unescaped('name'),
    ),
    typed(
      'export function route(user: { name: string }) { return new RegExp(String.raw`^/${user.name}/\\d+`); }',
      unescaped('user.name'),
    ),
    typed(
      'export function route(id: `user-${string}`) { return new RegExp(`^/${id}$`); }',
      unescaped('id'),
    ),
    typed(
      'export function route(name: string) { return new RegExp(`^${escapeHtml(name)}$`); }\ndeclare function escapeHtml(value: string): string;',
      unescaped('escapeHtml(name)'),
    ),
    typed(
      'export function route(names: string[]) { const pattern = names.join("|"); return new RegExp(`^(?:${pattern})$`); }',
      unescaped('pattern'),
    ),
    typed(
      'export function has(text: string, name: string) { const typed = `\\b${name}`; return [typed, `${name}=`].some((pattern) => new RegExp(pattern, "u").test(text)); }',
      unescaped('name'),
    ),
    typed(
      'export function has(text: string, name: string) { const patterns = [String.raw`\\b${name}`]; for (const pattern of patterns) { if (new RegExp(pattern).test(text)) { return true; } } return false; }',
      unescaped('name'),
    ),
    typed(
      'export function routes(names: string[]) { return names.map((name) => new RegExp(`^/${name}/`)); }',
      unescaped('name'),
    ),
    typed(
      'export function has(text: string, name: string) { const patterns = [, ...[name], `${name}=`]; for (const pattern of patterns) { if (new RegExp(pattern).test(text)) { return true; } } return false; }',
      unescaped('name'),
    ),
    typed(
      'export function routes(names: string[]) { const found = []; for (const name of names) { found.push(new RegExp(`^/${name}/`)); } return found; }',
      unescaped('name'),
    ),
    typedJs(
      '/** @param {string} name */\nexport function route(name) { return new RegExp(`^/${name}/`); }',
      unescaped('name'),
    ),
    typedJs(
      '/** @param {string} text */\nexport function has(text) { return text.match("a.b"); }',
      stringPattern('match'),
    ),
  ],
});

typescriptRuleTester().run('no-string-as-regex without types', ruleModule(rule), {
  valid: ['export function has(text) { return text.match("a.b"); }'],
  invalid: [],
});
