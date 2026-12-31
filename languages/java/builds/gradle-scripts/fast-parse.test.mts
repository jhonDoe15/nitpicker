import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';

const GRADLE_DIRECTORY = path.resolve(import.meta.dirname, '../../gradle');
const NAMED_ARGUMENT_COMMAND =
  /(?:^|[{;)=]|\belse\b)\s*[A-Za-z_][\w.?]*(?:\[[^\]]*\][\w.?]*)?[ \t]+(?:'[^']*',[ \t]*)?'?\w+'?:(?!:)/u;
const BARE_LITERAL_IN_TERNARY = /(?<!\?)\?\s*\[/u;
const SLOW_FORMS = [
  "project.apply from: 'a'",
  "exclude group: 'b'",
  "if (kotlin) apply from: 'c'",
  "nitpickerPit('d') { exclude group: 'e' }",
  "apply plugin:'f'",
  "implementation 'g', transitive: false",
  "project.ext['h'].apply from: 'i'",
  'def j = k ? [l] : m',
  '    ? [n: o] : [:]',
];
const FAST_FORMS = [
  "apply(from: 'a')",
  "exclude(group: 'b')",
  "    release : 'c',",
  "tasks.register('d', type: Copy) {",
  'def e = f ? ([g]) : [:]',
  'def h = i ?: [j]',
  "def k = l ? 'm' : 'n'",
];

function slowLines(text: string): string[] {
  return text
    .split('\n')
    .filter((line) => NAMED_ARGUMENT_COMMAND.test(line) || BARE_LITERAL_IN_TERNARY.test(line));
}

const scripts = readdirSync(GRADLE_DIRECTORY, { recursive: true, encoding: 'utf8' }).filter(
  (file) => file.endsWith('.gradle'),
);

describe('Gradle scripts and the fast mode of the Groovy parser', () => {
  it('knows the forms that end the fast mode', () => {
    expect(slowLines([...SLOW_FORMS, ...FAST_FORMS].join('\n'))).toEqual(SLOW_FORMS);
  });

  it('finds the init script', () => {
    expect(scripts).toContain('nitpicker.init.gradle');
  });

  it.each(scripts)('uses none of them (%s)', (script) => {
    expect(slowLines(readFileSync(path.join(GRADLE_DIRECTORY, script), 'utf8'))).toEqual([]);
  });
});
