import { useRuleScripts, pythonLines as code } from '../../../test-support/python-rule-scripts.mts';

const TLS = 'tls-verification-off';

const { itOutcomes, describeRules } = useRuleScripts(TLS, {
  enabled: process.env['NITPICKER_PYTHON_E2E'] === '1',
});

const FLAG = '"--ignore-certificate-errors"';
const at = (line: number) => [`${TLS}:${String(line)} --ignore-certificate-errors`];

describeRules('tls-verification-off: the text of the browser flag', () => {
  itOutcomes('passes a flag that only a message or a comparison gets', [
    [
      'returned to a function that shows it',
      code(
        'def problem():',
        `    return ${FLAG}`,
        '',
        '',
        'def show(text):',
        '    print(text)',
        '',
        '',
        'def f():',
        '    show(problem())',
      ),
      [],
    ],
    [
      'returned as the name of a problem',
      code(
        'def problem(text):',
        `    return ${FLAG} if text else None`,
        '',
        '',
        'def check(text):',
        '    found = problem(text)',
        '    if found is not None:',
        '        return Finding(found)',
        '    return None',
      ),
      [],
    ],
    [
      'one of the texts to look for',
      code('def f(given):', `    return given in (${FLAG}, "-k")`),
      [],
    ],
    [
      'a constant that is only compared',
      code(`FLAG = ${FLAG}`, '', '', 'def f(given):', '    return given == FLAG'),
      [],
    ],
    ['in an error', code('def f():', `    raise ValueError(${FLAG})`), []],
    [
      'an option of this program',
      code('def f(parser):', `    parser.add_argument(${FLAG}, action="store_true")`),
      [],
    ],
  ]);

  itOutcomes('reports a flag that reaches a program', [
    ...[
      ['given to an unknown object', '    browser.start(flag())'],
      ['stored on an object', '    browser.flags = flag()'],
      ['stored in a list', '    browser.arguments[0] = flag()'],
      ['added to a command', '    command = "chrome "', '    command += flag()'],
      ['given to a function that lists it', '    start(flag())'],
      ['part of a command', '    os.popen("chrome " + flag())'],
      ['named on the way', '    if (extra := flag()):', '        browser.start(extra)'],
    ].map(([name = '', ...body]): readonly [string, string, readonly string[]] => [
      name,
      code(
        'import os',
        'def flag():',
        `    return ${FLAG}`,
        'def start(extra):',
        '    os.execvp("chromium", ["chromium", extra])',
        'def f(browser):',
        ...body,
      ),
      at(3),
    ]),
    [
      'read as a property',
      code(
        'class Browser:',
        '    @property',
        '    def flag(self):',
        `        return ${FLAG}`,
        '',
        '    def start(self, options):',
        '        options.add_argument(self.flag)',
      ),
      at(4),
    ],
    [
      'the arguments of a process',
      code(
        'import subprocess',
        '',
        '',
        'def f():',
        `    subprocess.run(["chromium", ${FLAG}], check=True)`,
      ),
      at(5),
    ],
    [
      'a constant in the arguments',
      code(`FLAG = ${FLAG}`, '', '', 'def f(options):', '    options.add_argument(FLAG)'),
      at(1),
    ],
    [
      'returned to a caller that adds it',
      code(
        'def flag():',
        `    return ${FLAG}`,
        '',
        '',
        'def f(options):',
        '    options.add_argument(flag())',
      ),
      at(2),
    ],
    [
      'returned to a caller that lists it',
      code(
        'def flag():',
        `    return ${FLAG}`,
        '',
        '',
        'def f(start):',
        '    extra = flag()',
        '    start(["chromium", extra])',
      ),
      at(2),
    ],
    [
      'returned as a list of arguments',
      code('def f():', `    return ["--headless", ${FLAG}]`),
      at(2),
    ],
    ['kept on an object', code('def f(browser):', `    browser.flag = ${FLAG}`), at(2)],
  ]);
});
