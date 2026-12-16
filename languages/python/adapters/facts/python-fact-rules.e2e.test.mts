import { afterEach, describe, expect, it } from 'vitest';
import { exceptionHint } from '../../../../shared/rules/exceptions.mts';
import { textOf } from '../../../../shared/values/readers.mts';
import { createFactsProjects } from './test-support/facts-projects.mts';

const pythonE2eEnabled = process.env['NITPICKER_PYTHON_E2E'] === '1';

const DOC_RULE = 'doc-comment-content';
const MODULE = 'src/shop/mod.py';
const { factsOf, cleanup } = createFactsProjects();

afterEach(cleanup);

type Files = Readonly<Record<string, string>>;
type Options = { base?: Files; moves?: unknown };

function findingsOf(rule: string, files: Files, options?: Options) {
  return factsOf(files, options)
    .findings()
    .filter((finding) => finding.rule === rule);
}

function docFindings(code: string) {
  return findingsOf(DOC_RULE, { [MODULE]: code }).map(({ identity, location }) => [
    identity,
    location?.line,
  ]);
}

describe.skipIf(!pythonE2eEnabled)('doc-comment-content over docstrings', () => {
  it.each([
    ['a function', 'def load_user():\n    """Load the user."""\n', ['load_user']],
    [
      'stopwords and stems',
      'def load_users():\n    """Returns the loaded user."""\n',
      ['load_users'],
    ],
    ['a class', 'class OrderRepository:\n    """Repository of orders."""\n', ['OrderRepository']],
    ['a class called a class', 'class Order:\n    """Order class."""\n', ['Order']],
    [
      'a method, by its scope',
      'class A:\n    def total_price(self):\n        """The total price."""\n',
      ['A.total_price'],
    ],
    [
      'a docstring that adds a fact',
      'def load_user():\n    """Raises KeyError for an unknown id."""\n',
      [],
    ],
    ['a module docstring', '"""Users."""\n', []],
    [
      'an Args section that says more',
      'def get_user(user_id):\n    """Get the user.\n\n    Args:\n        user_id: Database key, not the login.\n    """\n',
      [],
    ],
    [
      'a one-line Returns section',
      'def get_user():\n    """Get the user.\n\n    Returns: The login name.\n    """\n',
      [],
    ],
    [
      'a :raises: field that says more',
      'def get_user():\n    """Get the user.\n\n    :raises KeyError: for an unknown id.\n    """\n',
      [],
    ],
    [
      'a bullet list that says more',
      'def get_user():\n    """Get the user.\n\n    - from the cache first\n    """\n',
      [],
    ],
    [
      'empty sections',
      'def get_user(user_id):\n    """Get the user.\n\n    :param user_id:\n    :returns:\n    """\n',
      ['get_user'],
    ],
  ])('restating: %s', (_name, code, qualifiers) => {
    expect(docFindings(code).map(([identity]) => identity)).toEqual(
      qualifiers.map((qualifier) => `doc-comment:${qualifier}:restating`),
    );
  });

  it('leaves test docstrings alone, as the TypeScript preset does in test files', () => {
    expect(
      findingsOf(DOC_RULE, {
        'tests/test_orders.py': 'def test_order_total():\n    """Test order total."""\n',
      }),
    ).toEqual([]);
  });

  it('reports at the docstring line', () => {
    expect(docFindings('def load_user():\n\n    """Load the user."""\n')).toEqual([
      ['doc-comment:load_user:restating', 3],
    ]);
  });

  const docstring = (lines: readonly string[]) =>
    `def render():\n    """${lines.join('\n    ')}\n    """\n`;
  const longMessage = (lines: number) =>
    `This doc comment's description is ${String(lines)} lines (limit 10). Keep the non-obvious point, a unit, a limit or an edge case, and put the rest in names and types. ${textOf(exceptionHint(DOC_RULE, MODULE))}`;

  it('reports more than 10 description lines with the count', () => {
    const [finding, ...others] = findingsOf(DOC_RULE, {
      [MODULE]: docstring([
        'One.',
        'Two.',
        'Three.',
        '',
        'Four.',
        'Five.',
        'Six.',
        'Seven.',
        'Eight.',
        'Nine.',
        'Ten.',
        'Eleven.',
      ]),
    });

    expect(others).toEqual([]);
    expect([finding?.identity, finding?.path, finding?.symbol, finding?.location?.line]).toEqual([
      'doc-comment:render:long',
      MODULE,
      'render',
      2,
    ]);
    expect(finding?.message).toBe(longMessage(11));
  });

  it.each([
    [
      '10 lines',
      ['One.', 'Two.', 'Three.', 'Four.', 'Five.', 'Six.', 'Seven.', 'Eight.', 'Nine.', 'Ten.'],
    ],
    [
      'a bullet list',
      ['One.', '', '- a', '- b', '  more b', '* c', '1. d', '2) e', 'Two.', 'Three.'],
    ],
    [
      'Google sections',
      ['One.', 'Two.', '', 'Args:', '    a: x.', '    b: y.', '    c: z.', 'Returns:', '    w.'],
    ],
    [
      ':param fields',
      ['One.', ':param a: x.', ':param b: y.', ':param c: z.', ':returns: w.', ':raises E: v.'],
    ],
    [
      'numpy sections',
      ['One.', '', 'Parameters', '----------', 'a : int', '    x.', 'b : int', '    y.'],
    ],
    ['doctest examples', ['One.', '>>> render()', "''", '>>> render()', "''", '>>> 1', '1']],
    [
      'a literal block',
      ['One.', 'Example::', '', '    a = 1', '    b = 2', '    c = 3', '    d = 4', '    e = 5'],
    ],
    [
      'a code-block directive',
      [
        'One.',
        '',
        '.. code-block:: python',
        '',
        '    a = 1',
        '    b = 2',
        '    c = 3',
        '    d = 4',
      ],
    ],
    [
      'a fenced block',
      ['One.', '', '```', 'a = 1', 'b = 2', 'c = 3', 'd = 4', 'e = 5', '```', 'Two.'],
    ],
    [
      'one-line sections',
      ['One.', 'Two.', 'Returns: x.', 'Raises ValueError: y.', 'Note: z.', 'more z.', 'and z.'],
    ],
    [
      'version directives, as JSDoc @since and @deprecated',
      [
        'One.',
        'Two.',
        'Three.',
        'Four.',
        '',
        '.. versionadded:: 2.0',
        '.. versionchanged:: 2.1',
        '    Takes a list.',
        '.. deprecated:: 3.0',
        '    Use draw.',
      ],
    ],
  ])('does not count %s', (_name, lines) => {
    expect(docFindings(docstring(lines))).toEqual([]);
  });

  it.each([
    [
      'a note directive',
      [
        'One.',
        '',
        '.. note::',
        '',
        '    a',
        '    b',
        '    c',
        '    d',
        '    e',
        '    f',
        '    g',
        '    h',
        '    i',
      ],
      11,
    ],
    [
      'prose after a doctest',
      [
        'One.',
        '>>> render()',
        "''",
        '',
        'Two.',
        'Three.',
        'Four.',
        'Five.',
        'Six.',
        'Seven.',
        'Eight.',
        'Nine.',
        'Ten.',
        'Eleven.',
      ],
      11,
    ],
  ])('counts %s', (_name, lines, count) => {
    expect(
      findingsOf(DOC_RULE, { [MODULE]: docstring(lines) }).map(({ message }) => message),
    ).toEqual([longMessage(count)]);
  });
});

const TOTAL = [
  'def total(items, rate):',
  '    subtotal = sum(item.price * item.count for item in items)',
  '    discount = subtotal * rate if subtotal > 100 else 0',
  '    return round(subtotal - discount, 2)',
  '',
].join('\n');
const EDITED_TOTAL = TOTAL.replace(
  'round(subtotal - discount, 2)',
  'round(subtotal - discount, 3)',
);

describe.skipIf(!pythonE2eEnabled)('sibling-copy-edit over the base facts', () => {
  const siblingEdits = (files: Files, options?: Options) =>
    findingsOf('sibling-copy-edit', files, options).map(({ path, identity }) => [path, identity]);

  it('reports an edit to one of two copies that leaves the other as it was', () => {
    const base = { 'src/shop/a.py': TOTAL, 'src/shop/b.py': TOTAL };

    expect(
      siblingEdits({ 'src/shop/a.py': EDITED_TOTAL, 'src/shop/b.py': TOTAL }, { base }),
    ).toEqual([['src/shop/a.py', 'sibling-copy:total']]);
    expect(siblingEdits({ 'src/shop/a.py': EDITED_TOTAL, 'src/shop/b.py': TOTAL })).toEqual([]);
    expect(
      siblingEdits({ 'src/shop/a.py': EDITED_TOTAL, 'src/shop/b.py': EDITED_TOTAL }, { base }),
    ).toEqual([]);
  });

  it('follows a moved file to its base copy', () => {
    const base = { 'src/shop/old.py': TOTAL, 'src/shop/b.py': TOTAL };
    const head = { 'src/shop/a.py': EDITED_TOTAL, 'src/shop/b.py': TOTAL };

    expect(siblingEdits(head, { base })).toEqual([]);
    expect(siblingEdits(head, { base, moves: [['src/shop/old.py', 'src/shop/a.py']] })).toEqual([
      ['src/shop/a.py', 'sibling-copy:total'],
    ]);
  });
});

function rows(findings: readonly { rule: string; path: string; identity: string }[]) {
  return findings.map(({ rule, path, identity }) => [rule, path, identity]);
}

const LOADS = 'def loads(text):\n    return text\n';
const OTHER_LOADS = 'def loads(text):\n    return text.strip()\n';

describe.skipIf(!pythonE2eEnabled)('exported-name-collision over imports', () => {
  const collisions = (importer: string) =>
    rows(
      findingsOf('exported-name-collision', {
        'src/app/__init__.py': '',
        'src/app/fast.py': LOADS,
        'src/app/pure.py': OTHER_LOADS,
        'src/app/use.py': importer,
      }),
    );
  const BOTH = [
    ['exported-name-collision', 'src/app/fast.py', 'collision:loads'],
    ['exported-name-collision', 'src/app/pure.py', 'collision:loads'],
  ];

  it.each([
    [
      'a platform gate',
      'import sys\n\nif sys.platform == "win32":\n    from app.fast import loads\nelse:\n    from app.pure import loads\n',
    ],
    [
      'a version gate with elif',
      'import sys\n\nif sys.version_info >= (3, 12):\n    from app.fast import loads\nelif sys.version_info >= (3, 10):\n    from app.pure import loads\nelse:\n    loads = None\n',
    ],
    [
      'a try/except ImportError fallback',
      'try:\n    from app.fast import loads\nexcept ImportError:\n    from app.pure import loads\n',
    ],
    [
      'a try/except ModuleNotFoundError fallback',
      'try:\n    from app.fast import loads\nexcept (ModuleNotFoundError, OSError):\n    from app.pure import loads\n',
    ],
    [
      'dotted strings in a registry',
      'PARSERS = {"fast": "app.fast.loads", "pure": "app.pure.loads"}\n',
    ],
  ])('spares alternative implementations and references: %s', (_name, importer) => {
    expect(collisions(importer)).toEqual([]);
  });

  it.each([
    [
      'two module-level imports',
      'from app.fast import loads\nfrom app.pure import loads as pure_loads\n',
    ],
    [
      'a second import in the same function',
      'def read(t):\n    from app.fast import loads\n    from app.pure import loads\n    return loads(t)\n',
    ],
    [
      'a function-local import that shadows a module-level one',
      'from app.fast import loads\n\n\ndef read(t):\n    from app.pure import loads\n    return loads(t)\n',
    ],
    [
      'imports inside two functions',
      'def a(t):\n    from app.fast import loads\n    return loads(t)\n\n\ndef b(t):\n    from app.pure import loads\n    return loads(t)\n',
    ],
    [
      'an import under the main block',
      'from app.fast import loads\n\nif __name__ == "__main__":\n    from app.pure import loads\n',
    ],
    [
      'an except clause that is not about imports',
      'try:\n    from app.fast import loads\nexcept ValueError:\n    from app.pure import loads\n',
    ],
  ])('reports %s', (_name, importer) => {
    expect(collisions(importer)).toEqual(BOTH);
  });
});

describe.skipIf(!pythonE2eEnabled)('duplicate-definition over overloads', () => {
  const overloaded = (body: string) =>
    `from typing import overload\n\n\n@overload\ndef get(key: str) -> str: ...\n@overload\ndef get(key: str, default: int) -> str | int: ...\ndef get(key, default=None):\n    ${body}\n`;

  it('compares the implementations, with the overload stubs folded in as TypeScript does', () => {
    const store = (first: string, second: string) =>
      findingsOf('duplicate-definition', {
        'src/app/__init__.py': '',
        'src/app/redis.py': overloaded(first),
        'src/app/memory.py': overloaded(second),
        'src/app/use.py': 'from app import memory, redis\n',
      });

    expect(store('return key', 'return default')).toEqual([]);
    expect(rows(store('return key', 'return key'))).toHaveLength(2);
  });
});

const MANAGE = 'import sys\n\nif __name__ == "__main__":\n    sys.exit(0)\n';
const DJANGO_APP = {
  'manage.py': MANAGE,
  'src/shop/__init__.py': '',
  'src/shop/admin.py': 'class OrderAdmin:\n    pass\n',
  'src/shop/templatetags/__init__.py': '',
  'src/shop/templatetags/money.py': 'def cents(value):\n    return value * 100\n',
  'src/shop/models.py':
    'def upload_to(instance, name):\n    return name\n\n\ndef get_version():\n    return 1\n',
  'src/shop/migrations/__init__.py': '',
  'src/shop/migrations/0001_initial.py':
    'import shop.models\n\n\nclass Migration:\n    fields = [shop.models.upload_to]\n',
  'tests/test_shop.py':
    'from shop.admin import OrderAdmin\nfrom shop.models import get_version, upload_to\nfrom shop.templatetags.money import cents\n\n\ndef test_all():\n    assert OrderAdmin and upload_to and cents and get_version\n',
};
const TEST_ONLY_GET_VERSION = [['test-only-export', 'src/shop/models.py', 'exports:get_version']];

function testOnly(files: Files) {
  return rows(findingsOf('test-only-export', files));
}

describe.skipIf(!pythonE2eEnabled)('test-only-export and modules a framework loads', () => {
  it('counts Django convention modules and only the attributes a migration uses', () => {
    expect(testOnly(DJANGO_APP)).toEqual(TEST_ONLY_GET_VERSION);
  });

  it('counts a dotted string only for the name it spells', () => {
    expect(
      testOnly({
        ...DJANGO_APP,
        'src/app/__init__.py': '',
        'src/app/settings_names.py': 'WIDGET = 1\n\n\ndef preview():\n    return 2\n',
        'src/app/billing.py': 'def refund():\n    return 3\n',
        'src/app/registry.py':
          'import logging\n\nWIDGETS = ["app.settings_names.WIDGET"]\nlog = logging.getLogger("app.billing")\n',
        'src/shop/views.py':
          'def check(request, action):\n    return request.user.has_perm(f"shop.{action}_order")\n',
        'tests/test_app.py':
          'from app.billing import refund\nfrom app.settings_names import WIDGET, preview\n\n\ndef test_app():\n    assert WIDGET and preview and refund\n',
      }),
    ).toEqual([
      ['test-only-export', 'src/app/billing.py', 'exports:refund'],
      ['test-only-export', 'src/app/settings_names.py', 'exports:preview'],
      ...TEST_ONLY_GET_VERSION,
    ]);
  });

  it('counts the names a dynamic import fetches from the modules it loads', () => {
    expect(
      testOnly({
        'src/app/__init__.py': '',
        'src/app/plugins/__init__.py':
          'import importlib\n\n\ndef load(name):\n    return getattr(importlib.import_module(f"app.plugins.{name}"), "export")\n',
        'src/app/plugins/csv_export.py':
          'def export(rows):\n    return rows\n\n\ndef preview(rows):\n    return rows\n',
        'src/app/main.py': 'from app.plugins import load\n\nload("csv_export")\n',
        'tests/test_plugins.py':
          'from app.plugins.csv_export import export, preview\n\n\ndef test_export():\n    assert export and preview\n',
      }),
    ).toEqual([['test-only-export', 'src/app/plugins/csv_export.py', 'exports:preview']]);
  });

  it('applies framework names and convention modules only to a Django application', () => {
    const library = {
      'pyproject.toml':
        '[project]\nname = "lib"\nversion = "1"\n\n[project.optional-dependencies]\ndjango = ["django"]\n\n[dependency-groups]\ndev = ["pytest-django"]\n',
      'src/lib/__init__.py': '',
      'src/lib/settings.py': 'class Config:\n    debug = True\n',
      'tests/test_lib.py':
        'from lib.settings import Config\n\n\ndef test_config():\n    assert Config.debug\n',
    };
    const reported = [['test-only-export', 'src/lib/settings.py', 'files:src/lib/settings.py']];

    expect(testOnly(library)).toEqual(reported);
    expect(
      testOnly({
        ...library,
        'pyproject.toml': '[project]\nname = "lib"\nversion = "1"\ndependencies = ["django>=5"]\n',
      }),
    ).toEqual([]);
    expect(testOnly({ ...library, 'manage.py': MANAGE })).toEqual([]);
  });

  it('still reports a project module only the tests use', () => {
    expect(
      testOnly({
        ...DJANGO_APP,
        'src/shop/helpers.py': 'def helper():\n    return 1\n',
        'tests/test_helpers.py':
          'from shop.helpers import helper\n\n\ndef test_h():\n    assert helper()\n',
      }),
    ).toEqual([
      ['test-only-export', 'src/shop/helpers.py', 'files:src/shop/helpers.py'],
      ...TEST_ONLY_GET_VERSION,
    ]);
  });
});

describe.skipIf(!pythonE2eEnabled)('copy scope', () => {
  const COMMAND = `class Command:\n${TOTAL.replace('def total(', 'def handle(self, ')
    .split('\n')
    .map((line) => (line === '' ? line : `    ${line}`))
    .join('\n')}`;
  const siblingRows = (head: Files, base: Files) =>
    rows(findingsOf('sibling-copy-edit', head, { base }));
  const base = {
    'src/blog/__init__.py': '',
    'src/blog/a.py': TOTAL,
    'src/blog/cmd.py': COMMAND,
    'src/shop/__init__.py': '',
    'src/shop/a.py': TOTAL,
    'src/shop/cmd.py': COMMAND,
  };
  const head = { ...base, 'src/shop/cmd.py': COMMAND.replace('2)', '3)') };

  it('compares sibling copies across the packages of one distribution', () => {
    expect(siblingRows({ ...head, 'src/shop/a.py': EDITED_TOTAL }, base)).toEqual([
      ['sibling-copy-edit', 'src/shop/a.py', 'sibling-copy:total'],
      ['sibling-copy-edit', 'src/shop/cmd.py', 'sibling-copy:Command'],
    ]);
  });

  it('skips the names Django requires in a Django application', () => {
    expect(siblingRows({ ...head, 'manage.py': MANAGE }, { ...base, 'manage.py': MANAGE })).toEqual(
      [],
    );
  });

  it('keeps sibling copies within a distribution, and duplicates across them', () => {
    const PYPROJECT = '[project]\nname = "part"\nversion = "1"\n';
    const parts = {
      'src/one/pyproject.toml': PYPROJECT,
      'src/one/a.py': TOTAL,
      'src/two/pyproject.toml': PYPROJECT,
      'src/two/a.py': TOTAL,
      'src/one/main.py': 'from one.a import total\n\nprint(total([], 0))\n',
      'src/two/main.py': 'from two.a import total\n\nprint(total([], 0))\n',
    };

    expect(siblingRows({ ...parts, 'src/one/a.py': EDITED_TOTAL }, parts)).toEqual([]);
    expect(rows(findingsOf('duplicate-definition', parts))).toEqual([
      ['duplicate-definition', 'src/one/a.py', 'duplicate:total'],
      ['duplicate-definition', 'src/two/a.py', 'duplicate:total'],
    ]);
  });
});

describe.skipIf(!pythonE2eEnabled)('public-alternative-bypass over Python packages', () => {
  const INIT = 'from .invoice import Invoice\n\n__all__ = ["Invoice"]\n';
  const DEEP = 'from shop.billing.invoice import Invoice, draft\n\nUSED = (Invoice, draft)\n';
  const files = {
    'src/shop/__init__.py': '',
    'src/shop/billing/__init__.py': INIT,
    'src/shop/billing/invoice.py': 'class Invoice:\n    pass\n\n\ndef draft():\n    return 1\n',
    'src/shop/billing/refund.py': 'from shop.billing.invoice import Invoice\n\nREFUND = Invoice\n',
    'src/shop/orders.py': DEEP,
    'src/shop/main.py': DEEP,
    'tests/test_orders.py':
      'from shop.billing.invoice import Invoice\n\n\ndef test_it():\n    assert Invoice\n',
  };
  const bypasses = (project: Files) =>
    findingsOf('public-alternative-bypass', project).map(({ path, allowedForm }) => [
      path,
      allowedForm,
    ]);

  it('reports an import around a package that lists the name in __all__, and keeps the rest', () => {
    expect(bypasses(files)).toEqual([['src/shop/orders.py', 'Import Invoice from shop.billing.']]);
    expect(
      bypasses({ ...files, 'src/shop/billing/__init__.py': 'from .invoice import Invoice\n' }),
    ).toEqual([]);
  });
});
