import { describe, expect, it } from 'vitest';
import { Linter } from 'eslint';
import { syntaxBans } from '../../test-support/strict-scopes.mts';
import { isReportOnly } from '../../../../adapters/eslint/report-only/report-only.mts';

const ADVICE = /^(?:Return|Leave) early instead of using `else`/u;
const ELSE_BANS = await syntaxBans(ADVICE);

function reportedLines(code: string): number[] {
  const messages = new Linter().verify(code, [
    { rules: { 'no-restricted-syntax': ['error', ...ELSE_BANS] } },
  ]);
  expect(messages.filter(({ fatal }) => fatal)).toEqual([]);
  return messages.filter(({ message }) => ADVICE.test(message)).map(({ line }) => line);
}

const inFunction = (body: string): string => `export function run(items, item) {\n${body}\n}\n`;
const inLoop = (body: string): string => inFunction(`  for (const entry of items) {\n${body}\n  }`);

describe('an else after a branch that always leaves', () => {
  it.each([
    ['return', inFunction('  if (item) {\n    return 1;\n  } else {\n    send(item);\n  }'), 3],
    [
      'a chain whose branches all leave, once',
      inFunction(
        '  if (item) {\n    return 1;\n  } else if (items) {\n    return 2;\n  } else {\n    log();\n  }',
      ),
      3,
    ],
    [
      'a var, which may be declared twice',
      inFunction('  if (item) {\n    return 1;\n  } else {\n    var sent = 1;\n  }'),
      3,
    ],
    ['return without braces', inFunction('  if (item) return 1;\n  else send(item);'), 2],
    [
      'throw',
      inFunction('  if (!item) {\n    throw new Error();\n  } else {\n    send(item);\n  }'),
      3,
    ],
    ['throw without braces', inFunction('  if (!item) throw new Error();\n  else send(item);'), 2],
    [
      'continue',
      inLoop('    if (entry) {\n      continue;\n    } else {\n      send(entry);\n    }'),
      4,
    ],
    ['break', inLoop('    if (entry) {\n      break;\n    } else {\n      send(entry);\n    }'), 4],
    ['break without braces', inLoop('    if (entry) break;\n    else send(entry);'), 3],
    [
      'work before the throw',
      inFunction(
        '  if (!item) {\n    log();\n    throw new Error();\n  } else {\n    send(item);\n  }',
      ),
      4,
    ],
  ])('is reported once after %s', (_form, code, line) => {
    expect(reportedLines(code)).toEqual([line]);
  });

  it.each([
    [
      'a branch that goes on',
      inFunction('  if (item) {\n    log();\n  } else {\n    send(item);\n  }'),
    ],
    ['no else', inFunction('  if (!item) {\n    throw new Error();\n  }\n  send(item);')],
    [
      'only the else leaves',
      inFunction('  if (item) {\n    send(item);\n  } else {\n    throw new Error();\n  }'),
    ],
    [
      'a loop that ends itself',
      inFunction(
        '  if (item) {\n    for (const entry of items) {\n      break;\n    }\n  } else {\n    send(item);\n  }',
      ),
    ],
    [
      'a throw inside a function in the branch',
      inFunction(
        '  if (item) {\n    later(() => {\n      throw new Error();\n    });\n  } else {\n    send(item);\n  }',
      ),
    ],
    [
      'a branch that leaves on one path',
      inFunction(
        '  if (item) {\n    if (items) {\n      throw new Error();\n    }\n    log();\n' +
          '  } else {\n    send(item);\n  }',
      ),
    ],
    [
      'an earlier branch of the chain that goes on',
      inFunction(
        '  if (item) {\n    send(item);\n  } else if (items) {\n    throw new Error();\n' +
          '  } else {\n    log();\n  }',
      ),
    ],
    [
      'an earlier branch that goes on before a return',
      inFunction('  if (item) send(item);\n  else if (items) return 1;\n  else log();'),
    ],
    [
      'a name the else declares that is used again',
      inFunction(
        '  if (item) {\n    return 1;\n  } else {\n    const sent = 1;\n    send(sent);\n  }\n' +
          '  const sent = 2;\n  send(sent);',
      ),
    ],
    [
      'a function the else declares',
      inFunction(
        '  if (item) {\n    throw new Error();\n  } else {\n    function send() {}\n    send();\n  }',
      ),
    ],
  ])('is left alone with %s', (_form, code) => {
    expect(reportedLines(code)).toEqual([]);
  });
});

describe('the level of an else that is not needed', () => {
  it.each([
    ['return', '  if (item) return 1;\n  else send(item);', false],
    ['throw', '  if (item) throw new Error();\n  else send(item);', true],
    ['continue', '  for (;;) if (item) continue;\n    else send(item);', true],
    ['break', '  for (;;) if (item) break;\n    else send(item);', true],
  ])('after %s', (_jump, body, reportOnly) => {
    const messages = new Linter().verify(inFunction(body), [
      { rules: { 'no-restricted-syntax': ['error', ...ELSE_BANS] } },
    ]);

    expect(messages.map(({ ruleId, message }) => isReportOnly(String(ruleId), message))).toEqual([
      reportOnly,
    ]);
  });
});
