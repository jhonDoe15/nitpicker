import { describe, expect, it } from 'vitest';
import { describeRuleFinding } from '../../typed/rule-hint-views.mts';
import { allowedForm } from './test-support/allowed-form.mts';

const missed = (error: string, fix: string) =>
  `\`load\` can also raise ${error}, which the \`except\` clause does not list: that failure escapes the handler and crashes the request or task instead of taking the fallback or error path; ${fix}`;
const asserted = (origin: string) =>
  `\`assert x\` checks a value that comes from outside this function (${origin}): when it is missing the request or job crashes with an \`AssertionError\` instead of handling it, and \`python -O\` removes the check`;
const zero = (place: string) =>
  `\`sys.exit(0)\` ${place} ends the program with status 0, so scripts and CI jobs treat the failure as a success`;
const unescaped = (value: string, language: string) =>
  `\`${value}\` is put into ${language} as plain text, so a parenthesis, \`*\`, quote or backslash in it changes which entries match or makes the filter invalid`;
const twins = (side: string, has: string, lacking: string) =>
  `\`fetch\` and \`<sync twin>\` are twins, but only the ${side} one ${has}: \`${lacking}\` does not, so sync and async callers get different results`;

describe('failure, filter and twin descriptions', () => {
  it.each([
    [
      'except-misses-raised-exception',
      'load misses ValueError',
      missed(
        'ValueError',
        'catch the common base, `except ValueError` (it covers `JSONDecodeError` and `UnicodeDecodeError`)',
      ),
    ],
    [
      'except-misses-raised-exception',
      'load misses KeyError',
      missed('KeyError', 'add `KeyError` to the handler'),
    ],
    ['assert-on-external-state', 'x|get()', asserted('`get()`')],
    ['assert-on-external-state', 'x|Job.name', asserted('the nullable field `Job.name`')],
    [
      'exit-status-zero-on-failure',
      'subprocess.run(a)|returncode',
      '`subprocess.run(a)` runs a program in a command and never reads its exit status, so the command exits 0 even when the program failed and scripts and CI jobs treat the run as a success',
    ],
    [
      'exit-status-zero-on-failure',
      'failed|flag',
      '`failed` is read only to print the failure: the command still exits with status 0, so scripts and CI jobs treat the failed run as a success',
    ],
    ['exit-status-zero-on-failure', 'sys.exit(0)|except', zero('in an `except` block')],
    ['exit-status-zero-on-failure', 'sys.exit(0)', zero('right after an error message')],
    ['filter-unescaped-value', 'scim|name', unescaped('name', 'a SCIM filter')],
    ['filter-unescaped-value', 'ldap|a|b', unescaped('a|b', 'an LDAP search filter')],
    ['async-twin-drift', 'fetch', twins('async', '<difference>', '<sync twin>')],
    [
      'async-twin-drift',
      'fetch|<sync twin>|call|close|sync',
      twins('sync', 'calls `close()`', 'fetch'),
    ],
    [
      'async-twin-drift',
      'fetch|<sync twin>|other|retries|async',
      twins('async', 'retries', '<sync twin>'),
    ],
    [
      'gettext-format-mismatch',
      'format|before',
      '`format` fills the text before the translation lookup, so the lookup uses the filled-in text, never finds the message id and the text is never translated',
    ],
    [
      'gettext-format-mismatch',
      'format|missing:name',
      'The arguments of `format` do not fit the placeholders of the translated text: the translated text needs `name`, which `format` does not give, so it raises at run time',
    ],
    [
      'gettext-format-mismatch',
      'format|unused:place',
      'The arguments of `format` do not fit the placeholders of the translated text: `place` fills no placeholder of the text',
    ],
    [
      'malformed-query-text',
      'operand|a =',
      'The query text `...a =...` has a comparison operator with no operand after it, so the statement fails on the path that uses this fragment',
    ],
    [
      'malformed-query-text',
      'joined|aWHERE',
      'The query parts join into `...aWHERE...`, which runs two words together',
    ],
    [
      'prefix-without-boundary',
      'origin|url.startswith(base)',
      '`url.startswith(base)` checks a bare origin, so `http://localhost.attacker.example` also matches',
    ],
    [
      'prefix-without-boundary',
      'segment|p.find("x")',
      '`p.find("x")` matches a directory name anywhere in the text, including `my-node_modules-cache/`',
    ],
    [
      'prefix-without-boundary',
      'path|p.startswith(q)',
      '`p.startswith(q)` is a text prefix check on a path, route or package name, so a sibling that only shares the text (`/foo` and `/foobar`) also matches',
    ],
    [
      'unanchored-affix-replace',
      'prefix|url.replace(a, "")',
      '`url.replace(a, "")` removes a prefix or URL part with a plain replace, which rewrites the first occurrence anywhere, not the leading part',
    ],
    [
      'case-mismatched-lookup',
      'key|lower|names|item',
      'The key is lower-cased but `names` holds values in their original case, so a value that is not already lower-case never matches',
    ],
    [
      'unpaged-listing',
      'list|s3.list_objects_v2',
      '`s3.list_objects_v2` returns one page (1000 keys), and the rest is silently ignored',
    ],
  ])('describe %s for %s', (rule, subject, description) => {
    expect(describeRuleFinding(rule, subject)).toBe(description);
  });
});
