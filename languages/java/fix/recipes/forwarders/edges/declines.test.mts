import { describe, expect, it } from 'vitest';
import {
  CALLER,
  FACADE,
  STRINGS,
  TARGET,
  WRAPPER,
  facade,
  run,
} from './test-support/edge-sources.mts';

function outcome(files: Readonly<Record<string, string>>, accepted?: RegExp) {
  const sources = { [STRINGS]: TARGET, [FACADE]: facade(WRAPPER), ...files };
  const result = run(sources, undefined, accepted);
  return {
    notes: result.notes,
    errors: result.result.toolErrors,
    kept: result.read(FACADE) === sources[FACADE],
  };
}

function declinedFor(reason: string) {
  return { notes: [reason], errors: [], kept: true };
}

const NOT_A_CANDIDATE = { notes: [], errors: [], kept: true };

function page(body: string, imports = 'import shop.Facade;\n'): string {
  return `package web;\n\n${imports}\nclass Page {\n${body}}\n`;
}

const CALL = '  String show() {\n    return Facade.trim("a");\n  }\n';
const BARE_CALL = '  String show() {\n    return trim("a");\n  }\n';

describe('a static method that is not taken for a forwarding wrapper', () => {
  it.each([
    [
      'takes varargs',
      '  static String join(String... parts) {\n    return Strings.join(parts);\n  }\n',
    ],
    [
      'declares an array behind a name',
      '  static int first(int values[]) {\n    return Strings.first(values);\n  }\n',
    ],
    [
      'has a parameter without a type',
      '  static String echo(text) {\n    return Strings.echo(text);\n  }\n',
    ],
    ['does more than call', '  static String same(String text) {\n    return text;\n  }\n'],
    ['sits in a nested class', `  static class Inner {\n  ${WRAPPER}  }\n`],
  ])('is silent about one that %s', (_case, member) => {
    expect(outcome({ [FACADE]: facade(member) })).toEqual(NOT_A_CANDIDATE);
  });
});

describe('a forwarding wrapper whose target cannot stand in for it', () => {
  it('stays when it declares exceptions', () => {
    const member = WRAPPER.replace('text) {', 'text) throws Exception {');

    expect(outcome({ [FACADE]: facade(member) })).toEqual(
      declinedFor('it declares thrown exceptions'),
    );
  });

  it.each([
    [
      'is an instance method',
      TARGET.replace('static ', ''),
      'the target is not a static method without thrown exceptions',
    ],
    ['is private', TARGET.replace('static ', 'private static '), 'the target is private'],
    [
      'sits in a class with supertypes',
      TARGET.replace('class Strings', 'class Strings extends Base'),
      'Strings has supertypes that could declare more trim methods',
    ],
  ])('stays when the target %s', (_case, target, reason) => {
    expect(outcome({ [STRINGS]: target })).toEqual(declinedFor(reason));
  });

  it('stays when a class of the same name is declared inside its file', () => {
    const source = `package shop;

import shop.util.Strings;

final class Facade {
${WRAPPER}
  static class Strings {}
}
`;

    expect(outcome({ [FACADE]: source })).toEqual(
      declinedFor('Strings is declared inside this file'),
    );
  });

  it('stays when a type it names may come from a wildcard import', () => {
    const member = '  static Path trim(Path path) {\n    return Strings.trim(path);\n  }\n';
    const source = `package shop;\n\nimport java.nio.file.*;\n\nfinal class Facade {\n${member}}\n`;
    const target = TARGET.replaceAll('String text', 'Path text').replace(
      'static String',
      'static Path',
    );

    expect(outcome({ [FACADE]: source, [STRINGS]: target })).toEqual(
      declinedFor('the target has another return type or parameter list'),
    );
  });
});

describe('a forwarding wrapper whose callers cannot be rewritten', () => {
  it.each([
    [
      'imports it statically',
      page(BARE_CALL, 'import static shop.Facade.trim;\n'),
      `${CALLER} imports trim statically`,
    ],
    [
      'imports every static member of its class',
      page(BARE_CALL, 'import static shop.Facade.*;\n'),
      `${CALLER} imports trim statically`,
    ],
    [
      'imports another class with the name of the target',
      page(CALL, 'import other.Strings;\nimport shop.Facade;\n'),
      `${CALLER} cannot reach the target trim`,
    ],
  ])('stays when a caller %s', (_case, caller, reason) => {
    expect(outcome({ [CALLER]: caller })).toEqual(declinedFor(reason));
  });

  it('stays when a doc comment refers to it', () => {
    const members = `${WRAPPER}\n  /** See {@link #trim}. */\n  void run() {}\n`;

    expect(outcome({ [FACADE]: facade(members) })).toEqual(
      declinedFor(`${FACADE} refers to trim in a doc comment`),
    );
  });

  it('stays when its class declares another method of that name', () => {
    const members = `${WRAPPER}\n  String trim(int width) {\n    return "";\n  }\n`;

    expect(outcome({ [FACADE]: facade(members) })).toEqual(
      declinedFor(`${FACADE} declares another trim inside Facade`),
    );
  });

  it('stays when a subclass inherits it', () => {
    const heir = 'src/main/java/shop/Heir.java';
    const files = {
      [FACADE]: facade(WRAPPER).replace('final class', 'class'),
      [heir]: 'package shop;\n\nclass Heir extends Facade {}\n',
    };

    expect(outcome(files)).toEqual(declinedFor(`${heir} extends Facade, which inherits trim`));
  });

  it('stays when a caller lies outside the files the fix covers', () => {
    const open = TARGET.replace('final class', 'public interface');

    expect(outcome({ [STRINGS]: open, [CALLER]: page(CALL) }, /shop\/.*\.java$/u)).toEqual(
      declinedFor(`${CALLER} is outside the files --fix covers`),
    );
  });
});

describe('uses of the name that are not calls of the wrapper', () => {
  it.each([
    ['a method reference on another type', '  Object show() {\n    return Other::trim;\n  }\n'],
    ['a field of that name', '  int trim = 1;\n'],
    ['a call of its own method of that name', BARE_CALL],
  ])('ignores %s', (_case, body) => {
    const result = run({
      [STRINGS]: TARGET,
      [FACADE]: facade(WRAPPER),
      [CALLER]: page(body, ''),
    });

    expect(result.read(CALLER)).toBe(page(body, ''));
    expect(result.read(FACADE)).toBe(facade(''));
  });
});
