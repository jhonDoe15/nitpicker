import { describe, expect, it } from 'vitest';
import { tokenizeJvm } from './jvm-tokens.mts';

function texts(source: string, kotlin = false): string[] {
  return tokenizeJvm(source, { kotlin }).map(({ text }) => text);
}

const RAW = '"""';

describe('tokenizeJvm on literals and comments', () => {
  it.each([
    ['a line comment that ends the file', 'a // tail', ['a']],
    ['a string that the line ends', '"open\nb', ['"open', 'b']],
    ['a string that the file ends', 'a "open', ['a', '"open']],
    ['a Java text block with an escape', `${RAW}\n\\" ${RAW} b`, [`${RAW}\n\\" ${RAW}`, 'b']],
  ])('reads %s', (_case, source, expected) => {
    expect(texts(source)).toEqual(expected);
  });

  it.each([
    ['braces inside a template', '"${ run { it } }"'],
    ['a string inside a template', '"${ name("}") }"'],
    ['a raw string inside a template', `"\${ ${RAW}}${RAW} }"`],
    ['a character inside a template', `"\${ '}' }"`],
    ['a comment inside a template', '"${ x /* } /* } */ */ }"'],
    ['a line comment inside a template', '"${ x // }\n }"'],
    ['a template inside a raw string', `${RAW} \${ "}" } ${RAW}`],
    ['extra quotes that end a raw string', `${RAW}say "hi"${RAW}"`],
  ])('reads %s as part of the Kotlin string', (_case, literal) => {
    expect(texts(`${literal} next`, true)).toEqual([literal, 'next']);
  });
});
