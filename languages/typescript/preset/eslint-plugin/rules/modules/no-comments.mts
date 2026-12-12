import { type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  docCommentContentReports as untypedDocCommentContentReports,
  commentSource,
  publicApiNode as untypedPublicApiNode,
} from './doc-comment-content.mts';
import { commentRemoval } from '../../fixes/comments/comment-removal.mts';
import { fixable } from '../../fixes/support/descriptors.mts';
import { validationBehavior as untypedValidationBehavior } from '../../../libraries/project-libraries.mts';
import {
  castTags,
  isJsdocBlock,
  parseJsdoc,
  type JsdocOptions,
  type JsdocProblem,
} from '../typed/jsdoc-views.mts';
import { perPolicy } from '../typed/policy-views.mts';
import type { LibraryChoices } from '../typed/policy-views.mts';
import type { SourceCode } from '../typed/node-views.mts';

type MessageIds =
  | 'typescriptSuppression'
  | 'eslintSuppression'
  | 'coverageSuppression'
  | 'comment'
  | 'jsdocProse'
  | 'jsdocUnsupportedTag'
  | 'jsdocMalformed'
  | 'jsdocAnyType'
  | 'jsdocNullType'
  | 'jsdocCast'
  | 'restatingDocComment'
  | 'longDocComment'
  | 'internalDocComment';
type CommentReport = {
  readonly messageId: MessageIds;
  readonly data?: Readonly<Record<string, unknown>>;
};
type Settings = {
  readonly jsdocTypes: boolean;
  readonly suppressionsOnly: boolean;
  readonly sourceCode: SourceCode;
};

const docCommentContentReports: (
  comment: TSESTree.Comment,
  node: TSESTree.Node,
) => CommentReport[] = untypedDocCommentContentReports;
function publicApiNode(
  sourceCode: SourceCode,
  comment: TSESTree.Comment,
): TSESTree.Node | undefined {
  return untypedPublicApiNode(commentSource(sourceCode), comment);
}
const validationBehavior: (libraries: LibraryChoices) => { readonly name: string } =
  untypedValidationBehavior;

const typescriptSuppression = /@ts-(?:ignore|expect-error|nocheck)\b/;
const eslintSuppression = /^\s*eslint-(?:disable|enable)\b/;
const coverageSuppression = /^[\s*]*((?:istanbul|c8|v8)\s+ignore|stryker\s+(?:disable|restore))\b/i;
const NON_COMMENTS = new Set<string>(['Shebang']);
const REMOVABLE = new Set([
  'comment',
  'internalDocComment',
  'restatingDocComment',
  'typescriptSuppression',
  'eslintSuppression',
  'coverageSuppression',
]);
const validationName = perPolicy((policy) => validationBehavior(policy.libraries).name);
const TOOL_DIRECTIVES = [
  'eslint\\b',
  'prettier-ignore',
  '@ts-check\\b',
  '@vitest-environment\\b',
  '@jest-environment\\b',
  '@jsx\\b',
  '@jsxImportSource\\b',
  '\\/\\s*<reference\\b',
  '#(?:region|endregion)\\b',
];
const toolDirective = new RegExp(`^\\s*(?:${TOOL_DIRECTIVES.join('|')})`);

function suppressionReport(comment: TSESTree.Comment): CommentReport[] | undefined {
  const suppression = typescriptSuppression.exec(comment.value);
  if (suppression) {
    return [{ messageId: 'typescriptSuppression', data: { directive: suppression[0] } }];
  }
  const coverage = coverageSuppression.exec(comment.value);
  if (coverage) {
    return [
      {
        messageId: 'coverageSuppression',
        data: { directive: (coverage[1] ?? '').replace(/\s+/g, ' ') },
      },
    ];
  }
  return eslintSuppression.test(comment.value) ? [{ messageId: 'eslintSuppression' }] : undefined;
}

function isMessageId(id: string): id is MessageIds {
  return Object.hasOwn(rule.meta.messages, id);
}

function problemReports(problems: readonly JsdocProblem[]): CommentReport[] {
  return problems.flatMap((problem) =>
    isMessageId(problem.messageId) ? [{ ...problem, messageId: problem.messageId }] : [],
  );
}

function jsdocReports(comment: TSESTree.Comment, sourceCode: SourceCode): CommentReport[] {
  const { tags, problems } = parseJsdoc(comment.value);
  const castsNextExpression = sourceCode.getTokenAfter(comment)?.value === '(';
  return [
    ...problemReports(problems),
    ...(castsNextExpression && castTags(tags).length > 0
      ? [{ messageId: 'jsdocCast' as const }]
      : []),
  ];
}

function plainCommentReports(comment: TSESTree.Comment, sourceCode: SourceCode): CommentReport[] {
  if (toolDirective.test(comment.value)) {
    return [];
  }
  if (!isJsdocBlock(comment)) {
    return [{ messageId: 'comment' }];
  }
  const node = publicApiNode(sourceCode, comment);
  if (!node) {
    return [{ messageId: 'internalDocComment' }];
  }
  return docCommentContentReports(comment, node);
}

function commentReports(
  comment: TSESTree.Comment,
  { jsdocTypes, sourceCode, suppressionsOnly }: Settings,
): CommentReport[] {
  const suppression = suppressionReport(comment);
  if (suppression !== undefined) {
    return suppression;
  }
  if (suppressionsOnly) {
    return [];
  }
  if (jsdocTypes && isJsdocBlock(comment)) {
    return jsdocReports(comment, sourceCode);
  }
  return plainCommentReports(comment, sourceCode);
}

export const rule: TSESLint.RuleModule<MessageIds, JsdocOptions> = {
  meta: {
    type: 'problem',
    fixable: 'code',
    docs: {
      description:
        'Allow only non-suppression tool directives as comments, plus doc comments on exported API',
    },
    schema: [
      {
        type: 'object',
        properties: { jsdocTypes: { type: 'boolean' }, suppressionsOnly: { type: 'boolean' } },
        additionalProperties: false,
      },
    ],
    messages: {
      typescriptSuppression:
        'Fix the type error or narrow the value; TypeScript suppression comments ({{directive}}) are not allowed. ' +
        'To test that a type rejects a value, assert `expectTypeOf(fn).parameter(0).not.toExtend<Value>()`.',
      eslintSuppression: 'Fix the violation; inline ESLint disables are not allowed.',
      coverageSuppression:
        'Test this code instead; coverage and mutation ignore comments ({{directive}}) hide untested code. An exception fits only when it truly cannot be tested.',
      comment:
        'Remove the comment and put the intent in code: a descriptive identifier, a named function, or a type. Only non-suppression tool directives may be comments.',
      jsdocProse:
        'JSDoc holds types only: remove the description text and put the intent in a descriptive identifier or a named function.',
      jsdocUnsupportedTag: `Remove the JSDoc tag @{{tag}}: JSDoc holds types only (@param, @returns, @type, @typedef, @template, @import).`,
      jsdocMalformed: 'Write the JSDoc tag as `{{usage}}`.',
      jsdocAnyType: `Do not use \`any\`, \`*\` or a bare \`?\` in a JSDoc type. Use \`unknown\` and parse it into a specific type at the boundary with {{validation}}, or write the specific type.`,
      jsdocNullType: `Use \`undefined\` for an absent value; \`null\` and the \`?T\` and \`T?\` forms are not allowed in a JSDoc type. Type it as optional with \`undefined\`.`,
      jsdocCast: `Do not assert with a JSDoc cast (\`/** @type {T} */ (value)\`). Narrow the value (a discriminated union check or a {{validation}} parse) or give it the correct type at its source. \`/** @type {const} */\` is allowed.`,
      restatingDocComment:
        'This doc comment only restates {{name}}. Delete it, or say what the name cannot: a unit, a limit, an edge case or why.',
      longDocComment:
        "This doc comment's description is {{lines}} lines (limit {{limit}}). Keep the non-obvious point, a unit, a limit or an edge case, and put the rest in names and types.",
      internalDocComment:
        'Doc comments are allowed only on exported declarations and the members of exported types. Remove this one and put the intent in code: a descriptive identifier, a named function, or a type.',
    },
  },
  create(context) {
    const settings: Settings = {
      jsdocTypes: context.options[0]?.['jsdocTypes'] === true,
      suppressionsOnly: context.options[0]?.['suppressionsOnly'] === true,
      sourceCode: context.sourceCode,
    };
    return {
      Program() {
        for (const comment of context.sourceCode.getAllComments()) {
          if (NON_COMMENTS.has(comment.type)) {
            continue;
          }
          for (const report of commentReports(comment, settings)) {
            const plan = REMOVABLE.has(report.messageId)
              ? commentRemoval(context.sourceCode, comment)
              : undefined;
            context.report(
              fixable(
                {
                  loc: comment.loc,
                  ...report,
                  data: { validation: validationName(), ...report.data },
                },
                plan,
              ),
            );
          }
        }
      },
    };
  },
};
