import {
  AFFIX_BOUNDARY_RULE,
  AFFIX_REPLACE_RULE,
  CASE_LOOKUP_RULE,
  PRECONDITION_MESSAGE_RULE,
  QUERY_TEXT_RULE,
  OBJECT_LISTING_RULE,
} from '../../../catalog/rules/review-rule-names.mts';
import { counterpartsOf } from '../../../../../shared/reference/counterparts.mts';
import { ruleEntry } from '../../../../../shared/reference/entry.mts';
import type { RuleEntry } from '../../../../../shared/reference/typed/entry-types.mts';
import { JVM_ANALYZERS, JVM_BUILDS } from '../../catalog-rules.mts';
import {
  AFFIX_BOUNDARY_ALLOWED,
  AFFIX_BOUNDARY_EXCEPTION_RULE,
} from '../../../adapters/review-rules/affix-boundaries/affix-boundaries.mts';
import {
  AFFIX_REPLACE_ALLOWED,
  AFFIX_REPLACE_EXCEPTION_RULE,
} from '../../../adapters/review-rules/affix-replace/affix-replace.mts';
import {
  CASE_LOOKUP_ALLOWED,
  CASE_LOOKUP_EXCEPTION_RULE,
} from '../../../adapters/review-rules/case-lookups/case-lookups.mts';
import {
  PRECONDITION_MESSAGE_ALLOWED,
  PRECONDITION_MESSAGE_EXCEPTION_RULE,
} from '../../../adapters/review-rules/precondition-messages/precondition-messages.mts';
import {
  QUERY_TEXT_ALLOWED,
  QUERY_TEXT_EXCEPTION_RULE,
} from '../../../adapters/review-rules/query-text/query-text.mts';
import {
  OBJECT_LISTING_ALLOWED,
  OBJECT_LISTING_EXCEPTION_RULE,
} from '../../../adapters/review-rules/object-listings/object-listings.mts';

const READ_FOR_IT =
  'Nitpicker reads the sources of every module for it and prints it as a PMD rule.';

const ENTRIES = [
  {
    rule: AFFIX_BOUNDARY_RULE,
    exception: AFFIX_BOUNDARY_EXCEPTION_RULE,
    anchor: 'paths-and-hosts-matched-by-text',
    allowed: AFFIX_BOUNDARY_ALLOWED,
    summary:
      'A `String` `startsWith` or `endsWith` on a path, route, ' +
      'package or host whose argument has no separator boundary: ' +
      '`path.startsWith(base)`, `host.endsWith(domain)`, ' +
      '`uri.startsWith("http://localhost")`.',
    why:
      `A text prefix also accepts a sibling that only shares the ` +
      `text (\`/foo\` matches \`/foobar\`, \`example.com\` matches ` +
      `\`evilexample.com\`), which leaks files, routes and cookies, ` +
      `or lets a redirect through. ${READ_FOR_IT}`,
  },
  {
    rule: AFFIX_REPLACE_RULE,
    exception: AFFIX_REPLACE_EXCEPTION_RULE,
    anchor: 'suffixes-and-prefixes-removed-by-replace',
    allowed: AFFIX_REPLACE_ALLOWED,
    summary:
      'A `String` `replace(".git", "")`, or `replace(suffix, "")`, ' +
      '`replace(root, "")` with a suffix, prefix or directory name, ' +
      'used to remove a suffix or prefix.',
    why:
      `\`replace\` removes every occurrence anywhere in the text, so ` +
      `\`blog.git.io\` loses its \`.git\` and a path that contains ` +
      `the directory twice is rewritten in the wrong place. ` +
      READ_FOR_IT,
  },
  {
    rule: CASE_LOOKUP_RULE,
    exception: CASE_LOOKUP_EXCEPTION_RULE,
    anchor: 'case-normalized-keys-in-collections-that-are-not',
    allowed: CASE_LOOKUP_ALLOWED,
    summary:
      'A `contains`, `get`, `containsKey`, `indexOf` or `remove` ' +
      'whose key is lower-cased or upper-cased, on a collection ' +
      'built from literals that are not in that case or from a ' +
      'parameter, or a key that is normalized where the collection ' +
      'is filled but passed as written to the lookup.',
    why:
      `The lookup misses every value that is not already in the ` +
      `key's case (a hint such as \`DISABLE_AUDIT_NAMES\` ignoring ` +
      `names with capitals). ${READ_FOR_IT}`,
  },
  {
    rule: PRECONDITION_MESSAGE_RULE,
    exception: PRECONDITION_MESSAGE_EXCEPTION_RULE,
    anchor: 'preconditions-whose-message-names-another-value',
    allowed: PRECONDITION_MESSAGE_ALLOWED,
    summary:
      'A precondition (`Assert.notNull`, `Objects.requireNonNull`, ' +
      '`Preconditions.checkState`, Kotlin `requireNotNull` and ' +
      '`require`) whose message starts with the name of another ' +
      'parameter or local, such as `Assert.notNull(timeToLive, ' +
      '"timeUnit must not be null")`.',
    why:
      `The failure points at the wrong argument, or the value the ` +
      `message names goes through unchecked. ${READ_FOR_IT}`,
  },
  {
    rule: QUERY_TEXT_RULE,
    exception: QUERY_TEXT_EXCEPTION_RULE,
    anchor: 'query-text-that-is-malformed-once-joined',
    allowed: QUERY_TEXT_ALLOWED,
    summary:
      'SQL text built by `+` or `+=` from literal parts that is ' +
      'malformed once the parts are joined: a comparison operator, ' +
      '`LIKE` or `IN` with no operand, an `INSERT` with different ' +
      'numbers of columns and values, or two parts joined with no ' +
      'space (`"... FROM t" + "WHERE ..."`).',
    why: `The statement fails on the path that uses the fragment, often an optional filter. ${READ_FOR_IT}`,
  },
  {
    rule: OBJECT_LISTING_RULE,
    exception: OBJECT_LISTING_EXCEPTION_RULE,
    anchor: 'object-store-and-search-listings-read-once',
    allowed: OBJECT_LISTING_ALLOWED,
    summary:
      'A `listObjectsV2` or `listObjects` call of the AWS, Aliyun or ' +
      'Tencent SDK in a method that never reads a page marker ' +
      '(`isTruncated`, `nextContinuationToken`, `getNextMarker`) and ' +
      'sets no `maxKeys(1)`, or a Jedis `ftSearch(index, query)` ' +
      'with no `limit` and no loop.',
    why:
      `The API returns one page (1000 keys, or 10 search documents), ` +
      `and the rest is silently ignored. ${READ_FOR_IT}`,
  },
];

export function minedEntries(): RuleEntry[] {
  return ENTRIES.map(({ rule, exception, anchor, ...fields }) =>
    ruleEntry({
      page: 'java-nitpicker',
      analyzers: JVM_ANALYZERS,
      builds: JVM_BUILDS,
      tool: 'pmd',
      rule,
      ...fields,
      exception: { key: 'exceptions', rule: exception },
      docs: [
        { label: 'Java preset guide', path: 'docs/java-preset.md', anchor },
        ...counterpartsOf(exception),
      ],
    }),
  );
}
