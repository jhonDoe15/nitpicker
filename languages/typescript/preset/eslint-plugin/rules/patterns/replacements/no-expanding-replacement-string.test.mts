import { typedRegexProject } from '../../regex/test-support/typed-project.mts';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-expanding-replacement-string.mts';

const { tester, typed, typedJs } = typedRegexProject('nitpicker-expanding-replacement-');

const TOO_DEEP =
  'on ? quote(a) : on ? quote(b) : on ? quote(c) : on ? quote(d) : on ? quote(e) : quote(f)';

function expanding(method: string, value: string) {
  return [{ messageId: 'expandingReplacement', data: { method, value } }];
}

tester.run('no-expanding-replacement-string', rule, {
  valid: [
    "export function fill(text: string) { return text.replace('{name}', 'a'); }",
    "export function fill(text: string) { return text.replace(/(\\d+)/, '$1.0'); }",
    "const FILLER = '<b>$&</b>';\nexport function fill(text: string) { return text.replace(/a/g, FILLER); }",
    `export function fill(text: string, name: string) { return text.replace(/a/g, \`$1\${name}\`); }`,
    "export function fill(text: string, name: string) { return text.replace(/(a)/g, '$1' + name); }",
    "export function fill(text: string, name: string) { return text.replace('{name}', () => name); }",
    "export function fill(text: string, name: string) { return text.replaceAll('{name}', function () { return name; }); }",
    "export function fill(text: string, make: () => string) { return text.replace('{name}', make); }",
    "export function fill(text: string, count: number) { return text.replace('{count}', String(count)); }",
    "export function fill(text: string, count: number) { return text.replace('{count}', count.toFixed(2)); }",
    `export function fill(text: string, count: number) { return text.replace('{count}', \`\${count}\`); }`,
    "export function fill(text: string, kind: 'a' | 'b') { return text.replace('{kind}', kind); }",
    "export function fill(text: string, name: string) { return text.replace('{name}', name.replace(/\\$/g, '$$$$')); }",
    "export function fill(text: string, name: string) { return text.replace('{name}', escapeReplacement(name)); }\ndeclare function escapeReplacement(value: string): string;",
    "export function fill(text: string, name: string) { return text.replace('{name}', name.replaceAll('$', '$$$$')); }",
    "export function fill(items: { replace(a: string, b: string): string }, name: string) { return items.replace('{name}', name); }",
    "export function fill(text: any, name: string) { return text.replace('{name}', name); }",
    "export function fill(text: string, flag: boolean) { return text.replace('{flag}', flag ? 'yes' : 'no'); }",
    typedJs("export function fill(text, name) { return text.replace('{name}', () => name); }"),
    "export function fill(text: string, name: string) { return text.split('{name}').join(name); }",
    "export function fill(text: string, name: string) { if (!name.includes('$')) { return text.replaceAll('{name}', name); } return text; }",
    "export function fill(text: string, name: string) { return !name.includes('$') ? text.replace('{name}', name) : text; }",
  ].map((code) => (typeof code === 'string' ? typed(code) : code)),
  invalid: [
    typed(
      "export function fill(text: string, name: string) { if (name.includes('$')) { return text.replace('{name}', name); } return text; }",
      expanding('replace', 'name'),
    ),
    typed(
      `export function fill(text: string, arg: unknown) { return text.replace(\`<<\${1}>>\`, String(arg)); }`,
      expanding('replace', 'String(arg)'),
    ),
    typed(
      'export function fill(css: string, dep: { placeholder: string; url: string }) { return css.replace(dep.placeholder, dep.url); }',
      expanding('replace', 'dep.url'),
    ),
    typed(
      "export function fill(text: string, make: ((value: string) => string)[]) { return text.replace('{a}', make[0]!(text)); }",
      expanding('replace', 'make[0]!(text)'),
    ),
    typed(
      "export function fill(text: string, name: string, method: 'trim') { return text.replace('{a}', name[method]()); }",
      expanding('replace', 'name[method]()'),
    ),
    typed(
      "export function fill(prompt: string, text: string) { return prompt.replace('{conversation}', text); }",
      expanding('replace', 'text'),
    ),
    typed(
      "export function fill(name: string, location: string) { return name.replace('{Location}', location); }",
      expanding('replace', 'location'),
    ),
    typed(
      'export function fill(html: string, title: string) { return html.replace(/%TITLE%/g, title); }',
      expanding('replace', 'title'),
    ),
    typed(
      "export function fill(text: string, name: string) { return text.replaceAll('{name}', name); }",
      expanding('replaceAll', 'name'),
    ),
    typed(
      `export function fill(text: string, name: string) { return text.replace('{name}', \`Dr. \${name}\`); }`,
      expanding('replace', `\`Dr. \${name}\``),
    ),
    typed(
      "export function fill(text: string, name: string) { return text.replace('{name}', name + '!'); }",
      expanding('replace', "name + '!'"),
    ),
    typed(
      "export function fill(text: string, name?: string) { return text.replace('{name}', name ?? ''); }",
      expanding('replace', "name ?? ''"),
    ),
    typed(
      "export function fill(text: string, name: string) { return text.replace('{name}', name.trim()); }",
      expanding('replace', 'name.trim()'),
    ),
    typed(
      "export function fill(text: string, url: URL) { return text.replace('{url}', url.href); }",
      expanding('replace', 'url.href'),
    ),
    typed(
      `export function fill(text: string, on: boolean) { return text.replace('{a}', ${TOO_DEEP}); }`,
      expanding('replace', TOO_DEEP),
    ),
  ],
});

tester.run('no-expanding-replacement-string for calls of unnamed functions', rule, {
  valid: [
    typed('export function fill(build: () => (value: string) => string) { return build()("a"); }'),
  ],
  invalid: [],
});

typescriptRuleTester().run('no-expanding-replacement-string without types', rule, {
  valid: [{ code: 'export function fill(text, name) { return text.replace(/a/g, name); }' }],
  invalid: [],
});

tester.run('no-expanding-replacement-string with an authored replacement', rule, {
  valid: [
    'export function fill(text: string) { return text.replaceAll(/[.]/g, String.raw`\\$&`); }',
    'const RAW = String.raw`\\$&`;\nexport function fill(text: string) { return text.replaceAll(/[.]/g, RAW); }',
    "const NAMES: Record<string, string> = { a: 'x', b: '$1' };\nexport function fill(text: string, key: string) { return text.replaceAll(/(a)/g, NAMES[key]); }",
    "const ALIASES: [RegExp, string][] = [[/^cp(\\d+)$/, 'windows-$1']];\nexport function fill(text: string) { return ALIASES.reduce((name, [pattern, alias]) => name.replace(pattern, alias), text); }",
    "const ALIASES: [RegExp, string][] = [[/a/, '$&']];\nexport function fill(text: string) { for (const [pattern, alias] of ALIASES) { text = text.replace(pattern, alias); } return text; }",
  ].map((code) => typed(code)),
  invalid: [
    typed(
      "export function fill(text: string, names: Record<string, string>) { return text.replace('a', names.a!); }",
      expanding('replace', 'names.a!'),
    ),
    typed(
      "export function fill(text: string, name: string) { const table = { a: name }; return text.replace('a', table.a); }",
      expanding('replace', 'table.a'),
    ),
    ...[
      '{ const [[, alias]] = [[1, text]]; return text.replace(/a/, alias); }',
      '{ const [, alias] = PAIRS[0]!; return text.replace(/a/, alias); }',
      '{ return PAIRS.reduce(([, alias]) => text.replace(/a/, alias)); }',
      '{ return PAIRS.map((other, [, alias]) => text.replace(/a/, alias)); }',
      '{ return each(([, alias]) => text.replace(/a/, alias)); }',
      '{ return PAIRS.map(function ([, alias]) { return text.replace(/a/, alias); }); }',
      '{ return SHORT.map(([, alias]) => text.replace(/a/, alias)); }',
    ].map((body) =>
      typed(
        `const PAIRS: any = [[1, '$&']]; const SHORT: any = [[1]]; declare const each: any;\nexport function fill(text: string): any ${body}`,
        expanding('replace', 'alias'),
      ),
    ),
  ],
});

tester.run('no-expanding-replacement-string: arithmetic', rule, {
  valid: [
    typed(
      "export function fill(text: string, a: any, b: any) { return text.replace('{n}', a - b); }",
    ),
  ],
  invalid: [],
});
