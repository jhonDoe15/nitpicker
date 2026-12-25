import { expect, it } from 'vitest';
import { useScripts } from '../../test-support/python-rule-scripts.mts';

const { reportOf, describeRules } = useScripts({
  enabled: process.env['NITPICKER_PYTHON_E2E'] === '1',
  hidden: ['self-recursion'],
});

const RULE = 'empty-sequence-access';
const HELPERS = `import sys
from typing import NoReturn


class Decline(Exception):
    pass


def refuse(reason):
    if reason:
        raise Decline(reason)
    raise Decline("no reason")


def stop(reason) -> NoReturn:
    sys.exit(reason)


def through(reason):
    refuse(reason)


def sometimes(reason):
    if reason:
        raise Decline(reason)


def giving(reason):
    if reason:
        return None
    raise Decline(reason)


def round_and_round(reason):
    round_and_round(reason)
`;

function first(body: string): string {
  return `import sys

from app import helpers
from app.helpers import giving, refuse, round_and_round, sometimes, stop, through


def first(rows, other):
    found = [row for row in rows if row.ok]
${body.replaceAll(/^/gmu, '    ')}
    return found[0]
`;
}

function found(source: string) {
  return reportOf({
    'app/__init__.py': '',
    'app/helpers.py': HELPERS,
    'app/main.py': source,
  })
    .filter(({ rule }) => rule === RULE)
    .map(({ path }) => path);
}

describeRules('a branch that calls a helper', () => {
  it.each([
    ['raises on every path', 'if not found:\n    refuse("none")'],
    ['is called through its module', 'if not found:\n    helpers.refuse("none")'],
    ['is annotated NoReturn', 'if not found:\n    stop("none")'],
    ['calls one that raises', 'if not found:\n    through("none")'],
    ['ends the program', 'if not found:\n    sys.exit(1)'],
    [
      'raises in both arms',
      'if not found:\n    if other:\n        refuse("a")\n    else:\n        raise ValueError',
    ],
  ])('leaves when the helper %s', (_, body) => {
    expect(found(first(body))).toEqual([]);
  });

  it.each([
    ['raises on some paths', 'if not found:\n    sometimes("none")'],
    ['returns on some paths', 'if not found:\n    giving("none")'],
    ['only calls itself', 'if not found:\n    round_and_round("none")'],
    ['is asked about another value', 'if not other:\n    refuse("none")'],
    ['is hidden by a variable', 'refuse = print\nif not found:\n    refuse("none")'],
    [
      'is caught',
      'if not found:\n    try:\n        refuse("none")\n    except ValueError:\n        pass',
    ],
  ])('goes on when the helper %s', (_, body) => {
    expect(found(first(body))).toEqual(['app/main.py']);
  });

  const SERVICE = `class Service:
    def refuse(self, reason):
        raise ValueError(reason)

    def first(self, rows):
        found = [row for row in rows if row.ok]
        if not found:
            self.refuse("none")
        return found[0]
`;
  const REPLACED = `

class Quiet(Service):
    pass


class Quieter(Quiet):
    def refuse(self, reason):
        print(reason)
`;

  it.each([
    ['a method', SERVICE],
    [
      'a static method called on its class',
      `${SERVICE.replace('def refuse(self, ', '@staticmethod\n    def refuse(').replace('self.refuse', 'Service.refuse')}${REPLACED}`,
    ],
  ])('leaves after %s that always raises', (_, source) => {
    expect(found(source)).toEqual([]);
  });

  it.each([
    ['a subclass replaces', `${SERVICE}${REPLACED}`],
    ['asks for a subclass', SERVICE.replace('ValueError(reason)', 'NotImplementedError(reason)')],
  ])('goes on after a method that %s', (_, source) => {
    expect(found(source)).toEqual(['app/main.py']);
  });

  const AFTER = `def first(rows, other):
    found = [row for row in rows if row.ok]
    if not found:
        quit("none")
    return found[0]
`;

  it.each([
    ['quit of the project', `def quit(why):\n    print(why)\n\n\n${AFTER}`],
    ['quit from the caller', AFTER.replace('other', 'quit')],
    [
      'name with two functions',
      `def quit(why):\n    raise ValueError(why)\n\n\ndef quit(why):\n    print(why)\n\n\n${AFTER}`,
    ],
    [
      'local import with the name of a helper',
      `def quit(why):\n    raise ValueError(why)\n\n\n${AFTER.replace('    found =', '    from log import quit\n\n    found =')}`,
    ],
    [
      'helper that may swallow its error',
      `class Swallow:\n    def __exit__(self, *error):\n        return True\n\n\ndef quit(why):\n    with Swallow():\n        raise ValueError(why)\n\n\n${AFTER}`,
    ],
    [
      'helper annotated with a class named Never',
      `class Never:\n    pass\n\n\ndef quit(why) -> Never:\n    return Never()\n\n\n${AFTER}`,
    ],
  ])('goes on after a %s', (_, source) => {
    expect(found(source)).toEqual(['app/main.py']);
  });

  it('leaves after the quit of Python', () => {
    expect(found(AFTER)).toEqual([]);
  });
});

describeRules('a value that is only set for a sequence with items', () => {
  it.each([
    [
      'leaves without it',
      'text = other(found[0]) if found else None\nif text is None or rows:\n    return None',
    ],
    [
      'leaves when it is falsy',
      'text = None if not found else other\nif not text:\n    return None',
    ],
    ['asserts it', 'text = other if found else None\nassert text is not None'],
  ])('proves the items when the code %s', (_, body) => {
    expect(found(first(body))).toEqual([]);
  });

  it.each([
    ['goes on without it', 'text = other if found else None\nif text is None:\n    print(rows)'],
    ['leaves with it', 'text = other if found else None\nif text is not None:\n    return None'],
    [
      'leaves for two reasons',
      'text = other if found else None\nif text is None and rows:\n    return None',
    ],
    [
      'takes an item out in between',
      'text = other if found else None\nfound.pop()\nif text is None:\n    return None',
    ],
    ['has another default', 'text = other if found else 0\nif text is None:\n    return None'],
    [
      'sets it again',
      'text = other if found else None\ntext = rows\nif text is None:\n    return None',
    ],
    [
      'depends on another list',
      'text = other if rows else None\nif text is None:\n    return None',
    ],
  ])('proves nothing when the code %s', (_, body) => {
    expect(found(first(body))).toEqual(['app/main.py']);
  });
});
