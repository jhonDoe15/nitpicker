import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';
import { exceptionHint } from '../../../../shared/rules/exceptions.mts';
import { findingsOf } from '../typed/java-values.mts';
import {
  DOC_COMMENT_TOOL,
  javaDocCommentsByEngine,
  readDocCommentFindings,
} from './doc-comment-findings.mts';
import { javaDocComments } from './java-doc-comments.mts';

const RULE = 'doc-comment-content';
const { temporaryRoot } = useGitFixtures();

function project(files: Readonly<Record<string, string>>): string {
  const root = temporaryRoot('nitpicker-doc-comments-');
  writeFiles(root, files);
  return root;
}

const FILES = {
  'app/src/main/java/shop/Orders.java': [
    'package shop;',
    'class Orders {',
    '  /** Gets the order total. */',
    '  int getOrderTotal() { return 0; }',
    '  /** Cents, rounded down. */',
    '  int total() { return 0; }',
    '}',
  ].join('\n'),
  'app/src/main/java/shop/build/Steps.java':
    'package shop.build;\nclass Steps {\n  /** The steps. */\n  int steps;\n}\n',
  'app/src/main/kotlin/shop/Cart.kt': [
    'package shop',
    '/**',
    ' * One.',
    ' * Two.',
    ' * Three.',
    ' * Four.',
    ' * Five.',
    ' * Six.',
    ' * Seven.',
    ' * Eight.',
    ' * Nine.',
    ' * Ten.',
    ' * Eleven.',
    ' */',
    'fun reconcile() = Unit',
  ].join('\n'),
  'app/src/test/java/shop/OrdersTest.java':
    'class OrdersTest {\n  /** Orders test. */\n  void ordersTest() {}\n}\n',
};
const MANIFEST = {
  sourceRoots: ['app/src/main/java', 'app/src/main/kotlin'],
  kotlinSourceRoots: ['app/src/main/kotlin'],
  testSourceRoots: ['app/src/test/java'],
};

function rows(findings: unknown) {
  return findingsOf(findings).map(({ tool, rule, path: file, identity, location }) => [
    tool,
    rule,
    file,
    identity,
    location?.line,
  ]);
}

describe('readDocCommentFindings', () => {
  it('reads the Java main sources in the java preset, package folders named build too', () => {
    const projectRoot = project(FILES);

    expect(
      rows(readDocCommentFindings({ projectRoot, manifest: MANIFEST, kotlin: false })),
    ).toEqual([
      [
        DOC_COMMENT_TOOL,
        RULE,
        'app/src/main/java/shop/build/Steps.java',
        'doc-comment:Steps.steps:restating',
        3,
      ],
      [
        DOC_COMMENT_TOOL,
        RULE,
        'app/src/main/java/shop/Orders.java',
        'doc-comment:Orders.getOrderTotal():restating',
        3,
      ],
    ]);
  });

  it('reads the Java and Kotlin main sources in the kotlin preset, each file once', () => {
    const projectRoot = project(FILES);

    expect(rows(readDocCommentFindings({ projectRoot, manifest: MANIFEST, kotlin: true }))).toEqual(
      [
        [
          DOC_COMMENT_TOOL,
          RULE,
          'app/src/main/java/shop/build/Steps.java',
          'doc-comment:Steps.steps:restating',
          3,
        ],
        [
          DOC_COMMENT_TOOL,
          RULE,
          'app/src/main/java/shop/Orders.java',
          'doc-comment:Orders.getOrderTotal():restating',
          3,
        ],
        [
          DOC_COMMENT_TOOL,
          RULE,
          'app/src/main/kotlin/shop/Cart.kt',
          'doc-comment:reconcile():long',
          2,
        ],
      ],
    );
  });

  it('reads in Node a file the engine did not answer', () => {
    const request = { projectRoot: project(FILES), manifest: MANIFEST, kotlin: false };

    expect(rows(readDocCommentFindings({ ...request, read: () => new Map() }))).toEqual(
      rows(readDocCommentFindings(request)),
    );
  });

  it('says how to fix it and how to lift it', () => {
    const projectRoot = project(FILES);
    const finding = findingsOf(
      readDocCommentFindings({ projectRoot, manifest: MANIFEST, kotlin: false }),
    ).find(({ symbol }) => symbol === 'getOrderTotal');

    expect(finding?.message).toBe(
      `This doc comment only restates getOrderTotal. Delete it, or say what the name cannot: a unit, a limit, an edge case or why. ${exceptionHint(RULE, 'app/src/main/java/shop/Orders.java')}`,
    );
  });

  it('skips a source root outside the project and one that does not exist', () => {
    const projectRoot = project(FILES);
    const manifest = { sourceRoots: ['../elsewhere', 'missing/src'], kotlinSourceRoots: [] };

    expect(readDocCommentFindings({ projectRoot, manifest, kotlin: true })).toEqual([]);
  });

  it('does not count <ul>/<ol> case lists or tag lines toward the length limit', () => {
    const projectRoot = project({
      'app/src/main/java/shop/Limits.java': [
        'package shop;',
        'class Limits {',
        '  /**',
        '   * Returns the effective limit.',
        '   * <ul>',
        '   *   <li>null input: default limit</li>',
        '   *   <li>negative: rejected</li>',
        '   *   <li>zero: clamped to minimum</li>',
        '   *   <li>above max: clamped</li>',
        '   *   <li>NaN: rejected</li>',
        '   * </ul>',
        '   * @param requested the caller limit',
        '   * @return the bounded limit',
        '   */',
        '  int limit(Integer requested) { return 0; }',
        '}',
      ].join('\n'),
    });

    expect(readDocCommentFindings({ projectRoot, manifest: MANIFEST, kotlin: false })).toEqual([]);
  });

  it('gives type-level Javadoc overviews a larger length budget than member docs', () => {
    const overview = Array.from({ length: 12 }, (_, i) => ` * Step ${String(i + 1)}.`);
    const tooLong = Array.from({ length: 21 }, (_, i) => ` * Line ${String(i + 1)}.`);
    const projectRoot = project({
      'app/src/main/java/shop/ShelfReportAssembler.java': [
        'package shop;',
        '/**',
        ...overview,
        ' */',
        'public class ShelfReportAssembler {}',
      ].join('\n'),
      'app/src/main/java/shop/Huge.java': [
        'package shop;',
        '/**',
        ...tooLong,
        ' */',
        'public interface Huge {}',
      ].join('\n'),
    });

    expect(
      rows(readDocCommentFindings({ projectRoot, manifest: MANIFEST, kotlin: false })),
    ).toEqual([
      [DOC_COMMENT_TOOL, RULE, 'app/src/main/java/shop/Huge.java', 'doc-comment:Huge:long', 2],
    ]);
  });

  it('allows multi-line member docs up to the raised limit and reports longer ones as descriptive', () => {
    const eleven = Array.from({ length: 11 }, (_, i) => `   * Note ${String(i + 1)}.`);
    const projectRoot = project({
      'app/src/main/java/shop/Poller.java': [
        'package shop;',
        'class Poller {',
        '  /**',
        '   * Maximum number of messages per poll.',
        '   * The broker caps this at 10; higher values are clamped.',
        '   * Kept low so a slow handler does not hold messages past their',
        '   * visibility timeout, which would redeliver them.',
        '   * Zero disables polling on standby workers.',
        '   * Negative values fail startup validation.',
        '   */',
        '  private int maxMessages = 10;',
        '  /**',
        ...eleven,
        '   */',
        '  void poll() {}',
        '}',
      ].join('\n'),
    });

    const findings = findingsOf(
      readDocCommentFindings({ projectRoot, manifest: MANIFEST, kotlin: false }),
    );
    expect(findings.map(({ identity, classification }) => [identity, classification])).toEqual([
      ['doc-comment:Poller.poll():long', 'descriptive'],
    ]);
  });
});

const EDGES = [
  '/** A box. */',
  '// 😀😀😀😀 {@code 😀}',
  '/** Zero\uFEFFwidth, next\u0085line, {@code 😀😀} see <pre>x</pre> @return {😀😀Foo} */',
  'record Faces(String 😀face) { String s = "😀😀😀😀😀😀"; }',
  'public record Box<T>(T value) {',
  '  /// Holds `it`.',
  '  /// Over two lines.',
  '  private final T it = null;',
  '  /* plain */ /** Banner. */ enum Side { LEFT }',
  '  /** ***** Section ***** */',
  '  /** ',
  '   * <ul><li>one</li></ul>',
  '   * <pre>{@code x}</pre>',
  '   * @param key the key',
  '   */',
  '  @Deprecated(since = "1") public static <K> K find(final K key, int[] counts) { return key; }',
  '  /** Not a declaration. */',
  '  static { String text = "/** not a comment */"; }',
  '}',
].join('\n');

describe('javaDocCommentsByEngine', () => {
  it.skipIf(findEngine(process.env) === undefined)('reads what Node reads', () => {
    const root = project({ 'Box.java': EDGES });
    const file = path.join(root, 'Box.java');

    const read = javaDocCommentsByEngine([file, path.join(root, 'Missing.java')]);

    expect([...read.keys()]).toEqual([file]);
    expect(read.get(file)).toEqual(JSON.parse(JSON.stringify(javaDocComments(EDGES))));
  });
});
