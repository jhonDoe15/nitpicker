import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { resolveConstant, stringValue } from '../../analysis/constant-resolution.mts';
import { syntaxChildren } from '../../decided/syntax.mts';
import { nameOf, type SourceCode } from '../../typed/node-views.mts';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import { chainOf, depthFirst } from '../../../../../../../shared/traversal.mts';
import {
  ASSERTION_FORMS,
  NULLISH_WRAPPERS,
  isFunction,
  operandsOf,
  unwrapOf,
} from '../../typed/syntax-views.mts';
import { lastNameOf } from '../construction/url-values.mts';
import { statementsAfter } from '../following-statements.mts';

type MessageId = 'slashOnly' | 'pathname';
type RuleContext = Readonly<TSESLint.RuleContext<MessageId, []>>;
type Guard = { readonly target: TSESTree.Node; readonly test: TSESTree.Node };

const TARGET_NAME = new RegExp(
  '(?:callback|redirect|return|next|continue|target|destination|goto|success)' +
    '(?:url|uri|to|path)?$|^(?:from|callback)$',
  'iu',
);
const BARE_SLASH_PATTERNS = new Set([
  '^\\/',
  '^\\/.*',
  '^\\/.+',
  '^\\/\\S*',
  '^\\/\\S+',
  '^\\/.*$',
  '^\\/\\S*$',
]);
const DOUBLE_SLASH_CHECK =
  /['"`]\/\/['"`]|startsWith\(['"`]\/\/|['"`]\\{2,}['"`]|%2f|%5c|\\\/\\\/|\(\?!|\[\^\/|\[\^\\\//iu;
const HELPER_CHECK = new RegExp(
  '\\b(?:isSafe|isValid|isAllowed|isLocal|isRelative|sanitiz|safeRedirect|validateRedirect)' +
    '\\w*\\(|new URL\\(|\\.origin\\b',
  'iu',
);
const SAME_ORIGIN_CHECK = /\.origin\b/u;
const REDIRECT_CALLS = new Set(['redirect', 'permanentRedirect', 'navigate', 'redirectTo']);
const ROUTER_METHODS = new Set(['push', 'replace', 'assign']);
const ROUTER_OWNER = /router|history|navigat|location/iu;

function isSlash(node: TSESTree.Node | undefined): boolean {
  return node !== undefined && stringValue(node) === '/';
}

function patternOf(node: TSESTree.Node): string | undefined {
  return node.type === AST_NODE_TYPES.Literal && 'regex' in node ? node.regex.pattern : undefined;
}

function testedTarget(value: TSESTree.CallExpression): TSESTree.Node | undefined {
  const { callee } = value;
  if (callee.type !== AST_NODE_TYPES.MemberExpression || callee.computed) {
    return undefined;
  }
  const method = nameOf(callee.property);
  if (method === 'startsWith' && isSlash(value.arguments[0])) {
    return callee.object;
  }
  return method === 'test' && BARE_SLASH_PATTERNS.has(String(patternOf(callee.object)))
    ? value.arguments[0]
    : undefined;
}

function slashOperand(value: TSESTree.BinaryExpression): TSESTree.Node | undefined {
  if (isSlash(value.right)) {
    return value.left;
  }
  return isSlash(value.left) ? value.right : undefined;
}

function indexedTarget(member: TSESTree.MemberExpression): TSESTree.Node | undefined {
  const { property } = member;
  return member.computed && stringValue(property) === undefined && nameOf(property) === undefined
    ? member.object
    : undefined;
}

function charAtTarget(call: TSESTree.CallExpression): TSESTree.Node | undefined {
  const { callee } = call;
  return callee.type === AST_NODE_TYPES.MemberExpression && nameOf(callee.property) === 'charAt'
    ? callee.object
    : undefined;
}

function comparedTarget(value: TSESTree.BinaryExpression): TSESTree.Node | undefined {
  const read = slashOperand(value);
  const inner = read && unwrapOf(read, NULLISH_WRAPPERS);
  if (inner?.type === AST_NODE_TYPES.MemberExpression) {
    return indexedTarget(inner);
  }
  return inner?.type === AST_NODE_TYPES.CallExpression ? charAtTarget(inner) : undefined;
}

function slashGuardTarget(node: TSESTree.Node): TSESTree.Node | undefined {
  const value = unwrapOf(node, NULLISH_WRAPPERS);
  if (value.type === AST_NODE_TYPES.CallExpression) {
    return testedTarget(value);
  }
  return value.type === AST_NODE_TYPES.BinaryExpression && ['===', '=='].includes(value.operator)
    ? comparedTarget(value)
    : undefined;
}

function isSink(node: TSESTree.CallExpression): boolean {
  const { callee } = node;
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return REDIRECT_CALLS.has(callee.name);
  }
  if (callee.type !== AST_NODE_TYPES.MemberExpression || callee.computed) {
    return false;
  }
  const method = String(nameOf(callee.property));
  return (
    REDIRECT_CALLS.has(method) ||
    (ROUTER_METHODS.has(method) && ROUTER_OWNER.test(String(lastNameOf(callee.object))))
  );
}

function flowsTarget(context: RuleContext, node: TSESTree.Node, text: string): boolean {
  const { sourceCode } = context;
  function mentions(part: TSESTree.Node): boolean {
    return sourceCode.getText(part).includes(text);
  }
  if (node.type === AST_NODE_TYPES.ReturnStatement) {
    return node.argument !== null && mentions(node.argument);
  }
  return (
    node.type === AST_NODE_TYPES.CallExpression && isSink(node) && node.arguments.some(mentions)
  );
}

function usesTarget(context: RuleContext, region: TSESTree.Node, text: string): boolean {
  return (
    [...depthFirst<TSESTree.Node>(region, syntaxChildren)].some((current) =>
      flowsTarget(context, current, text),
    ) ||
    (region.type !== AST_NODE_TYPES.BlockStatement &&
      context.sourceCode.getText(region).includes(text))
  );
}

function sinkArgument(node: TSESTree.CallExpression): TSESTree.Expression | undefined {
  const [argument] = node.arguments;
  return isSink(node) && argument?.type !== AST_NODE_TYPES.SpreadElement ? argument : undefined;
}

function leadingValue(argument: TSESTree.Expression): TSESTree.Node | undefined {
  const leading = chainOf<TSESTree.Node>(argument, (current) =>
    current.type === AST_NODE_TYPES.BinaryExpression ? current.left : undefined,
  ).reduce((_previous, link) => link, argument);
  const first = leading.type === AST_NODE_TYPES.TemplateLiteral ? leading.expressions[0] : leading;
  return first === undefined ? undefined : unwrapOf(first, ASSERTION_FORMS);
}

function isUrlConstruction(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.NewExpression &&
    node.callee.type === AST_NODE_TYPES.Identifier &&
    node.callee.name === 'URL' &&
    node.arguments[0] !== undefined
  );
}

function pathnameSink(
  context: RuleContext,
  node: TSESTree.CallExpression,
): TSESTree.Node | undefined {
  const argument = sinkArgument(node);
  const value = argument === undefined ? undefined : leadingValue(argument);
  if (value?.type !== AST_NODE_TYPES.MemberExpression || nameOf(value.property) !== 'pathname') {
    return undefined;
  }
  return isUrlConstruction(resolveConstant(context, value.object)) ? argument : undefined;
}

function scopeText(sourceCode: SourceCode, node: TSESTree.Node): string {
  return sourceCode.getText(ancestorsOf(node).find(isFunction) ?? sourceCode.ast);
}

function guardsIn(test: TSESTree.Node): Guard[] {
  return operandsOf(test, '&&').flatMap((part) => {
    const target = slashGuardTarget(part);
    return target === undefined ? [] : [{ target, test: part }];
  });
}

function reportGuards(context: RuleContext, guards: readonly Guard[], region: TSESTree.Node) {
  const { sourceCode } = context;
  for (const guard of guards) {
    const guardScope = scopeText(sourceCode, guard.test);
    if (
      TARGET_NAME.test(String(lastNameOf(guard.target))) &&
      !DOUBLE_SLASH_CHECK.test(guardScope) &&
      !HELPER_CHECK.test(guardScope) &&
      usesTarget(context, region, sourceCode.getText(guard.target))
    ) {
      context.report({ node: guard.test, messageId: 'slashOnly' });
    }
  }
}

export const rule: TSESLint.RuleModule<MessageId> = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Report a redirect target accepted as same-site only because it starts with a slash',
    },
    schema: [],
    messages: {
      slashOnly:
        'A target that starts with `/` can still be `//host` or `/\\host`, which browsers treat ' +
        'as another site. Resolve it against a fixed origin and compare the origin back ' +
        '(`new URL(value, base).origin === base`), or allow only exact paths.',
      pathname:
        'A same-origin pathname can still be `//host`, so redirecting to `pathname + search` ' +
        'can leave the site. Reject a pathname that starts with `//` or a backslash, or ' +
        'redirect to the resolved `URL` after comparing its origin.',
    },
  },
  create(context) {
    const { sourceCode } = context;
    function check(guards: readonly Guard[], region: TSESTree.Node): void {
      reportGuards(context, guards, region);
    }

    return {
      IfStatement(node: TSESTree.IfStatement) {
        check(guardsIn(node.test), node.consequent);
        const { test } = node;
        if (test.type === AST_NODE_TYPES.UnaryExpression && test.operator === '!') {
          const inner = guardsIn(test.argument);
          for (const statement of statementsAfter(node)) {
            check(inner, statement);
          }
        }
      },
      ConditionalExpression: (node: TSESTree.ConditionalExpression) => {
        check(guardsIn(node.test), node.consequent);
      },
      LogicalExpression: (node: TSESTree.LogicalExpression) => {
        if (node.operator === '&&') {
          check(guardsIn(node.left), node.right);
        }
      },
      CallExpression(node: TSESTree.CallExpression) {
        const argument = pathnameSink(context, node);
        const text = scopeText(sourceCode, node);
        if (
          argument !== undefined &&
          SAME_ORIGIN_CHECK.test(text) &&
          !DOUBLE_SLASH_CHECK.test(text)
        ) {
          context.report({ node: argument, messageId: 'pathname' });
        }
      },
    };
  },
};
