import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  calleeLabel,
  constructedName,
  type ModuleScope,
  type OrmBinding,
} from '../database/orm/orm-modules.mts';
import { findVariable, stringValue } from '../analysis/constant-resolution.mts';
import { nameOf } from '../typed/node-views.mts';
import {
  memberName,
  resolvedValue,
  staticKey,
  unwrapped,
  type Context,
} from '../security/security-values.mts';
import {
  either,
  keyState,
  MISSING,
  nestedState,
  optionsOf,
  postgresOptionsState,
  referencesOfDeclaredVariable,
  textState,
  UNKNOWN,
  type State,
  type Timeout,
} from './timeout-options.mts';

type Made = OrmBinding & { readonly name: string | undefined };
type Call = TSESTree.CallExpression | TSESTree.NewExpression;

const { DefinitionType } = TSESLint.Scope;

const AWS_MODULE = /^@aws-sdk\/client-/u;
const PG_MODULES = new Set(['pg', 'pg-pool']);
const PG_CLASSES = new Set(['Pool', 'Client']);
const MODULE_SCOPES = new Set(['module', 'global']);
const CLASS_NAME = /^[A-Z]/u;
const NOT_CLIENT = /(?:Command|Exception|Input|Output)$/u;
const HANDLERS = new Set(['NodeHttpHandler', 'NodeHttp2Handler', 'FetchHttpHandler']);

function importedKey(pattern: TSESTree.ObjectPattern, name: string): string | undefined {
  const property = pattern.properties.find(
    (entry) => entry.type === AST_NODE_TYPES.Property && nameOf(entry.value) === name,
  );
  return property === undefined ? undefined : staticKey(property);
}

function destructuredNamespace(
  scope: ModuleScope,
  declarator: TSESTree.VariableDeclarator | undefined,
): OrmBinding | undefined {
  const init = unwrapped(declarator?.init ?? undefined);
  const namespace =
    init?.type === AST_NODE_TYPES.Identifier ? scope.bindings.get(init.name) : undefined;
  return namespace?.imported === '*' ? namespace : undefined;
}

function destructuredMember(
  scope: ModuleScope,
  declarator: TSESTree.VariableDeclarator | undefined,
  name: string,
): OrmBinding | undefined {
  const pattern = declarator?.id;
  const namespace = destructuredNamespace(scope, declarator);
  return pattern?.type === AST_NODE_TYPES.ObjectPattern && namespace !== undefined
    ? { source: namespace.source, imported: importedKey(pattern, name) }
    : undefined;
}

function moduleBinding(scope: ModuleScope, target: TSESTree.Identifier): OrmBinding | undefined {
  const variable = findVariable(scope.context, target, target.name);
  const definition = variable?.defs[0];
  if (variable === undefined || !MODULE_SCOPES.has(variable.scope.type)) {
    return undefined;
  }
  const declarator = definition?.type === DefinitionType.Variable ? definition.node : undefined;
  return destructuredMember(scope, declarator, target.name) ?? scope.bindings.get(target.name);
}

function bindingOf(scope: ModuleScope, node: TSESTree.Node): OrmBinding | undefined {
  const target = unwrapped(node);
  return target.type === AST_NODE_TYPES.Identifier ? moduleBinding(scope, target) : undefined;
}

function namespaceOwner(scope: ModuleScope, node: TSESTree.Node): OrmBinding | undefined {
  const target = unwrapped(node);
  const owner =
    target.type === AST_NODE_TYPES.MemberExpression && memberName(target) === 'native'
      ? target.object
      : target;
  return bindingOf(scope, owner);
}

function constructed(scope: ModuleScope, callee: TSESTree.Node): Made | undefined {
  const target = unwrapped(callee);
  if (target.type === AST_NODE_TYPES.Identifier) {
    const binding = bindingOf(scope, target);
    return binding === undefined ? undefined : { ...binding, name: binding.imported };
  }
  if (target.type !== AST_NODE_TYPES.MemberExpression) {
    return undefined;
  }
  const owner = namespaceOwner(scope, target.object);
  return owner?.imported === '*' ? { ...owner, name: memberName(target) } : undefined;
}

function isAwsClient(made: Made): boolean {
  const name = made.name ?? '';
  return AWS_MODULE.test(made.source) && CLASS_NAME.test(name) && !NOT_CLIENT.test(name);
}

function listensOnConnect(context: Context, node: Call): boolean {
  return referencesOfDeclaredVariable(context, node.parent).some((reference) => {
    const member = reference.identifier.parent;
    const call = member.parent;
    return (
      member.type === AST_NODE_TYPES.MemberExpression &&
      memberName(member) === 'on' &&
      call?.type === AST_NODE_TYPES.CallExpression &&
      stringValue(call.arguments[0]) === 'connect'
    );
  });
}

function isPgClient(made: Made): boolean {
  if (made.source === 'pg-pool') {
    return made.name === '*';
  }
  return PG_MODULES.has(made.source) && made.name !== undefined && PG_CLASSES.has(made.name);
}

function isHandlerName(name: string | undefined): boolean {
  return name !== undefined && HANDLERS.has(name);
}

function isHandlerNew(value: TSESTree.Node): value is TSESTree.NewExpression {
  return value.type === AST_NODE_TYPES.NewExpression && isHandlerName(constructedName(value));
}

function isHandlerFactory(value: TSESTree.Node): value is TSESTree.CallExpression {
  return (
    value.type === AST_NODE_TYPES.CallExpression &&
    isHandlerName(calleeLabel(value)?.split('.')[0]) &&
    constructedName(value) === 'create'
  );
}

function handlerState(context: Context, node: TSESTree.Node): State {
  const value = resolvedValue(context, node);
  if (value?.type === AST_NODE_TYPES.ObjectExpression) {
    return requestTimeoutState(context, value);
  }
  if (value === undefined || !(isHandlerNew(value) || isHandlerFactory(value))) {
    return UNKNOWN;
  }
  return value.arguments.length === 0 ? MISSING : requestTimeoutState(context, value.arguments[0]);
}

function requestTimeoutState(context: Context, node: TSESTree.Node | undefined): State {
  const options = optionsOf(context, node);
  return options === undefined
    ? UNKNOWN
    : either([keyState(options, 'requestTimeout'), keyState(options, 'socketTimeout')]);
}

function awsState(context: Context, config: TSESTree.Node | undefined): State {
  if (config === undefined) {
    return MISSING;
  }
  const options = optionsOf(context, config);
  return options === undefined ? UNKNOWN : nestedState(options, 'requestHandler', handlerState);
}

function connectionState(context: Context, node: TSESTree.Node): State {
  const options = optionsOf(context, node);
  return options === undefined ? UNKNOWN : keyState(options, 'statement_timeout');
}

function postgresJsState(
  context: Context,
  args: readonly TSESTree.CallExpressionArgument[],
): State {
  const first = optionsOf(context, args[0]);
  const url = first === undefined ? args[0] : undefined;
  const settings = first === undefined ? optionsOf(context, args[1]) : first;
  const urlState = url === undefined ? MISSING : textState(context, url, MISSING);
  if (settings === undefined) {
    return args.length > 1 && first === undefined ? either([urlState, UNKNOWN]) : urlState;
  }
  return either([urlState, nestedState(settings, 'connection', connectionState)]);
}

function constructedTimeout(context: Context, made: Made, node: Call): Timeout | undefined {
  const [config] = node.arguments;
  if (isAwsClient(made)) {
    return { kind: 'aws', name: made.name, state: awsState(context, config) };
  }
  if (!isPgClient(made)) {
    return undefined;
  }
  const name = made.name === '*' ? 'Pool' : made.name;
  const state = listensOnConnect(context, node) ? UNKNOWN : postgresOptionsState(context, config);
  return { kind: 'database', name: `pg ${String(name)}`, state };
}

export function clientTimeout(scope: ModuleScope, node: Call): Timeout | undefined {
  const made = constructed(scope, node.callee);
  if (made === undefined) {
    return undefined;
  }
  const { context } = scope;
  if (node.type === AST_NODE_TYPES.NewExpression) {
    return constructedTimeout(context, made, node);
  }
  return made.source === 'postgres' && made.name === '*'
    ? { kind: 'database', name: 'postgres()', state: postgresJsState(context, node.arguments) }
    : undefined;
}
