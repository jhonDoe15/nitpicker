import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';

const GRADLE_DIRECTORY = path.resolve(import.meta.dirname, '../../gradle');
const NAMED_ARGUMENT_COMMAND = /^\s*[A-Za-z_][\w.]*[ \t]+\w+: /u;

function slowLines(text: string): string[] {
  return text.split('\n').filter((line) => NAMED_ARGUMENT_COMMAND.test(line));
}

const scripts = readdirSync(GRADLE_DIRECTORY, { recursive: true, encoding: 'utf8' }).filter(
  (file) => file.endsWith('.gradle'),
);

describe('Gradle scripts and the fast mode of the Groovy parser', () => {
  it('knows a command call with a named argument from one in parentheses', () => {
    expect(
      slowLines(
        ["project.apply from: 'a'", "exclude group: 'b'", "apply(from: 'c')", "key: 'd',"].join(
          '\n',
        ),
      ),
    ).toEqual(["project.apply from: 'a'", "exclude group: 'b'"]);
  });

  it('finds the init script', () => {
    expect(scripts).toContain('nitpicker.init.gradle');
  });

  it.each(scripts)('puts named arguments in parentheses (%s)', (script) => {
    expect(slowLines(readFileSync(path.join(GRADLE_DIRECTORY, script), 'utf8'))).toEqual([]);
  });
});
