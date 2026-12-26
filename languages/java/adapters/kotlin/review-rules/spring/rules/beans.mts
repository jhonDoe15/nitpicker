import { annotationIn, argumentOf } from '../spring-names.mts';
import { declaresBean } from './inherited/inherited.mts';
import { has, lockedScope, ownerOf, startupScopes } from '../spring-scopes.mts';
import {
  AUTOWIRED,
  BEAN,
  BEAN_FACTORIES,
  BOOT_APPLICATION,
  COMPONENT_SCAN,
  CONFIG_INITIALIZERS,
  CONFIGURATION,
  INJECT,
  LAZY,
  LOCATOR_INTERFACES,
  PERSISTENCE_INJECTION,
  POST_PROCESSORS,
  RESOURCE,
  SCOPE,
  STEREOTYPES,
  UNSHARED_SCOPES,
  VALUE,
} from '../spring-types.mts';
import type {
  ClassFact,
  Fqns,
  InvocationFact,
  Reported,
  SpringView,
} from '../typed/spring-shapes.mts';

const INJECTION = new Set([...AUTOWIRED, ...INJECT, ...RESOURCE]);
const PLAIN_COLLECTIONS = new Set<string | undefined>([
  'HashMap',
  'LinkedHashMap',
  'TreeMap',
  'ArrayList',
  'LinkedList',
  'HashSet',
  'LinkedHashSet',
  'TreeSet',
  'ArrayDeque',
  'mutableMapOf',
  'mutableListOf',
  'mutableSetOf',
  'hashMapOf',
  'linkedMapOf',
  'sortedMapOf',
  'arrayListOf',
  'hashSetOf',
  'linkedSetOf',
  'sortedSetOf',
]);
const MUTATORS = new Set([
  'add',
  'addAll',
  'put',
  'putAll',
  'remove',
  'removeIf',
  'removeAll',
  'retainAll',
  'clear',
  'putIfAbsent',
  'computeIfAbsent',
  'computeIfPresent',
  'compute',
  'merge',
  'replace',
  'replaceAll',
  'push',
  'pop',
  'poll',
  'offer',
  'addFirst',
  'addLast',
  'removeFirst',
  'removeLast',
  'getOrPut',
  'set',
  'plusAssign',
  'minusAssign',
]);
const THIS = /^this\./u;
const SINGLETON =
  /^(?:""|"singleton"|"application"|(?:[\w.]+\.)?SCOPE_(?:SINGLETON|APPLICATION))$/u;
const SCOPE_NAMES = new Set([undefined, 'value', 'scopeName']);

function classHas(view: SpringView, declared: ClassFact, fqns: Fqns): boolean {
  return annotationIn(view.resolve, declared.annotations, fqns) !== undefined;
}

function report(
  rule: string,
  declaration: { line: number; name: string; qualified?: string | undefined },
  owner: string | undefined,
): Reported {
  const name = declaration.qualified === undefined ? declaration.name : undefined;
  return {
    rule,
    line: declaration.line,
    symbol: [owner, name].filter((part) => part !== undefined && part !== '').join('.'),
  };
}

function constructorInjection(view: SpringView): Reported[] {
  const { file } = view;
  const properties = file.properties
    .filter((property) => has(view, property, INJECTION) || has(view, property, VALUE))
    .map((property) => report('SpringConstructorInjection', property, property.owner));
  const functions = file.functions
    .filter((fn) => fn.name !== '<init>')
    .filter((fn) => has(view, fn, INJECTION) || (has(view, fn, VALUE) && !has(view, fn, BEAN)))
    .map((fn) => report('SpringConstructorInjection', fn, fn.owner));
  return [...properties, ...functions];
}

function beans(view: SpringView): ClassFact[] {
  return view.file.classes.filter((declared) => classHas(view, declared, STEREOTYPES));
}

function sharedBean(view: SpringView, declared: ClassFact): boolean {
  const scope = annotationIn(view.resolve, declared.annotations, SCOPE);
  return (
    !classHas(view, declared, UNSHARED_SCOPES) &&
    (scope?.arguments ?? [])
      .filter(({ name }) => SCOPE_NAMES.has(name))
      .every(({ text }) => SINGLETON.test(text))
  );
}

function immutableBeans(view: SpringView): Reported[] {
  return beans(view).flatMap((declared) => {
    const shared = sharedBean(view, declared);
    return [
      ...declared.primaryParameters
        .filter(({ property }) => shared && property === 'var')
        .map((parameter) => report('SpringImmutableBeans', parameter, declared.qualified)),
      ...view
        .memberPropertiesOf(declared.qualified)
        .filter((property) => shared || property.owner !== declared.qualified)
        .filter((property) => property.var && !has(view, property, PERSISTENCE_INJECTION))
        .map((property) => report('SpringImmutableBeans', property, declared.qualified)),
    ];
  });
}

const BEAN_LOOKUPS = new Set([
  'getBean',
  'getBeansOfType',
  'getBeanNamesForType',
  'getBeanProvider',
  'getBeansWithAnnotation',
  'getBeanNamesForAnnotation',
  'containsBean',
]);

function lookingUpClasses(view: SpringView): Set<string> {
  return new Set(
    view.file.invocations
      .filter(({ name }) => BEAN_LOOKUPS.has(name))
      .map((invocation) => ownerOf(view, invocation)),
  );
}

function staticHolders(view: SpringView): string[] {
  const singletons = new Set(
    view.file.classes
      .filter(({ kind }) => kind === 'object' || kind === 'companion')
      .map(({ qualified }) => qualified),
  );
  return view.file.properties
    .filter(({ owner, type }) => singletons.has(owner) && view.is(type, BEAN_FACTORIES))
    .map(({ owner }) => owner);
}

function locates(declared: { qualified: string }, owners: string[]): boolean {
  return owners.some(
    (owner) => owner === declared.qualified || owner.startsWith(`${declared.qualified}.`),
  );
}

function serviceLocator(view: SpringView): Reported[] {
  const locators = [...lookingUpClasses(view), ...staticHolders(view)];
  return view.file.classes.flatMap((declared) => {
    if (!locates(declared, locators)) {
      return [];
    }
    const aware = declared.supers.some((type) => view.is(type, LOCATOR_INTERFACES))
      ? [report('SpringNoServiceLocator', declared, declared.qualified)]
      : [];
    if (
      classHas(view, declared, CONFIGURATION) ||
      classHas(view, declared, BOOT_APPLICATION) ||
      declared.supers.some(
        (type) => view.is(type, POST_PROCESSORS) || view.is(type, CONFIG_INITIALIZERS),
      )
    ) {
      return aware;
    }
    const typed = [
      ...declared.primaryParameters,
      ...view.propertiesOf(declared.qualified),
      ...view.functionsOf(declared.qualified).flatMap(({ parameters }) => parameters),
    ].filter(({ type }) => view.is(type, BEAN_FACTORIES));
    return [
      ...aware,
      ...typed.map((entry) => report('SpringNoServiceLocator', entry, declared.qualified)),
    ];
  });
}

function lazyInjection(view: SpringView): Reported[] {
  const { file } = view;
  return [
    ...file.properties.map((entry) => ({ entry, owner: entry.owner })),
    ...file.classes.flatMap((declared) =>
      declared.primaryParameters.map((entry) => ({ entry, owner: declared.qualified })),
    ),
    ...file.functions.flatMap((fn) =>
      fn.parameters.map((entry) => ({ entry, owner: `${fn.owner}.${fn.name}` })),
    ),
  ]
    .filter(({ entry }) => has(view, entry, LAZY))
    .map(({ entry, owner }) => report('SpringNoLazyInjection', entry, owner));
}

function configurationAnnotations(view: SpringView): Reported[] {
  return view.file.classes.flatMap((declared) => {
    const configuration = annotationIn(view.resolve, declared.annotations, CONFIGURATION);
    const boot = annotationIn(view.resolve, declared.annotations, BOOT_APPLICATION);
    const scan = annotationIn(view.resolve, declared.annotations, COMPONENT_SCAN);
    const lite =
      configuration !== undefined &&
      argumentOf(configuration, 'proxyBeanMethods') !== 'false' &&
      declaresBean(view, declared);
    const scanned =
      scan !== undefined ||
      (boot !== undefined &&
        boot.arguments.some(
          ({ name }) =>
            name !== undefined && ['scanBasePackages', 'scanBasePackageClasses'].includes(name),
        ));
    return [
      ...(lite ? [report('SpringLiteConfiguration', declared, declared.qualified)] : []),
      ...(scanned ? [report('SpringNoComponentScan', declared, declared.qualified)] : []),
    ];
  });
}

function mutates(view: SpringView, invocation: InvocationFact, name: string): boolean {
  const target = view.receiverOf(invocation);
  if (target?.text === undefined || target.text.replace(THIS, '') !== name) {
    return false;
  }
  return THIS.test(target.text) || !view.declaresLocally(target.scope, name);
}

function collectionState(view: SpringView): Reported[] {
  const startup = startupScopes(view);
  return beans(view)
    .filter((declared) => sharedBean(view, declared))
    .flatMap((declared) =>
      view
        .memberPropertiesOf(declared.qualified)
        .filter((property) => !property.var && PLAIN_COLLECTIONS.has(property.initializer))
        .filter((property) =>
          view.file.invocations.some(
            (invocation) =>
              MUTATORS.has(invocation.name) &&
              mutates(view, invocation, property.name) &&
              view
                .chain(invocation.scope)
                .some(({ qualified }) => qualified === declared.qualified) &&
              !startup(invocation.scope) &&
              !lockedScope(view, invocation.scope),
          ),
        )
        .map((property) => report('SpringBeanCollectionState', property, declared.qualified)),
    );
}

export const BEAN_RULES = [
  constructorInjection,
  immutableBeans,
  serviceLocator,
  lazyInjection,
  configurationAnnotations,
  collectionState,
];
