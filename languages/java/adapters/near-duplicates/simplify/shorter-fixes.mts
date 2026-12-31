import type { Node, Parser } from 'web-tree-sitter';
import { engineNoticeMessage } from '../../../../../shared/engine/notices/engine-notices.mts';
import { collectEngineNotices } from '../../../../../shared/engine/notices/notice-scope.mts';
import {
  conditionAnswer,
  crashesOf,
  type FoundShorter,
} from '../../../../../shared/rules/conditions/condition-rows.mts';
import { depthFirst } from '../../../../../shared/traversal.mts';
import type { Unit } from '../jvm-types.mts';

type UnitsOf = (program: Node, file: string) => Unit[];
type ReplaceEdit = {
  readonly type: 'replace';
  readonly path: string;
  readonly start: number;
  readonly end: number;
  readonly text: string;
};
export type ShorterFix = {
  readonly finding: {
    readonly tool: string;
    readonly rule: string;
    readonly path: string;
    readonly line: number;
  };
  readonly edits: readonly ReplaceEdit[];
};
export type Grammar = { readonly parser: Parser; readonly unitsOf: UnitsOf };
type Source = { readonly grammar: Grammar; readonly file: string; readonly text: string };
type Fixes = { readonly fixes: readonly ShorterFix[]; readonly notes: readonly string[] };

const TOOL = 'structure';
const RULE = 'shorter-condition';
const COMMENT = /\/[/*]/u;
const SPACE = /\s+/gu;
const OPERATOR_PARENTS = new Set([
  'binary_expression',
  'unary_expression',
  'instanceof_expression',
  'cast_expression',
  'field_access',
  'method_invocation',
  'array_access',
  'equality_expression',
  'comparison_expression',
  'conjunction_expression',
  'disjunction_expression',
  'prefix_expression',
  'additive_expression',
  'multiplicative_expression',
  'infix_expression',
  'elvis_expression',
  'as_expression',
  'check_expression',
  'navigation_expression',
  'call_expression',
  'range_expression',
]);

function compact(text: string): string {
  return text.replaceAll(SPACE, '');
}

function nodeFor(root: Node, site: FoundShorter): Node | undefined {
  const wanted = compact(site.condition);
  const found = [...depthFirst(root, (node: Node) => node.namedChildren)].filter(
    (node) => node.startPosition.row + 1 === site.line && compact(node.text) === wanted,
  );
  const ids = new Set(found.map(({ id }) => id));
  const outermost = found.filter((node) => !ids.has(Number(node.parent?.id)));
  return outermost.length === 1 ? outermost[0] : undefined;
}

function replacement(node: Node, form: string): string {
  return OPERATOR_PARENTS.has(String(node.parent?.type)) ? `(${form})` : form;
}

function fixOf(root: Node, site: FoundShorter, file: string): ShorterFix[] {
  const node = nodeFor(root, site);
  const line = site.line;
  if (
    node === undefined ||
    line === undefined ||
    COMMENT.test(node.text) ||
    compact(site.form) === compact(node.text)
  ) {
    return [];
  }
  return [
    {
      finding: { tool: TOOL, rule: RULE, path: file, line },
      edits: [
        {
          type: 'replace',
          path: file,
          start: node.startIndex,
          end: node.endIndex,
          text: replacement(node, site.form),
        },
      ],
    },
  ];
}

function withTree<Read>({ grammar, text }: Source, read: (root: Node) => Read[]): Read[] {
  const tree = grammar.parser.parse(text);
  if (tree === null) {
    return [];
  }
  try {
    return read(tree.rootNode);
  } finally {
    tree.delete();
  }
}

/** The edits that write each condition of the sources shorter, and a note for what was not checked. */
export function shorterFixes(sources: readonly Source[]): Fixes {
  const units = sources.flatMap((source) =>
    withTree(source, (root) => source.grammar.unitsOf(root, source.file)),
  );
  const { value: answer, notices } = collectEngineNotices(() =>
    conditionAnswer(units, { rules: [RULE], isExcepted: () => false }),
  );
  const found = Map.groupBy(answer.shorter, ({ unit }) => unit.file);
  const fixes = sources.flatMap((source) => {
    const sites = found.get(source.file) ?? [];
    return sites.length === 0
      ? []
      : withTree(source, (root) => sites.flatMap((site) => fixOf(root, site, source.file)));
  });
  const crashes = crashesOf(answer, RULE, TOOL).map(({ message }) => message);
  return { fixes, notes: [...notices.map(engineNoticeMessage), ...crashes] };
}
