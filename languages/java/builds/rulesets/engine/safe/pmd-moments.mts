const POST_CONSTRUCT = [
  "pmd-java:hasAnnotation('jakarta.annotation.PostConstruct')",
  "pmd-java:hasAnnotation('javax.annotation.PostConstruct')",
  "(@Name = 'afterPropertiesSet' and @Arity = 0)",
];

const INJECTION = [
  'org.springframework.context.annotation.Bean',
  'org.springframework.beans.factory.annotation.Autowired',
  'jakarta.inject.Inject',
  'javax.inject.Inject',
  'jakarta.annotation.Resource',
  'javax.annotation.Resource',
].map((name) => `pmd-java:hasAnnotation('${name}')`);

const STARTUP = [
  "(@Name = 'run' and @Arity = 1)",
  "(@Name = 'afterSingletonsInstantiated' and @Arity = 0)",
  "(@Name = 'onApplicationStart' and @Arity = 0)",
  "(@Name = 'afterApplicationStart' and @Arity = 0)",
];

const CONSTRUCTION = 'self::ConstructorDeclaration or self::Initializer[not(@Static = true())]';
const INIT = `self::ConstructorDeclaration or self::Initializer or self::MethodDeclaration[${[...POST_CONSTRUCT, ...INJECTION].join(' or ')}]`;

const MOMENTS: Readonly<Record<string, readonly string[]>> = {
  construction: [CONSTRUCTION],
  'post-construct': [`self::MethodDeclaration[${POST_CONSTRUCT.join(' or ')}]`],
  init: [INIT],
  startup: [`self::MethodDeclaration[${STARTUP.join(' or ')}]`],
  setup: [INIT, `self::MethodDeclaration[${STARTUP.join(' or ')}]`],
};

const ARGUMENT = /'([^']*)'/gu;

/**
 * What PMD reads for `nitpicker:runsAt(...)`: the nearest method, constructor or initializer
 * around the node declares one of the set-up moments by its own annotations or name. The other
 * moments, and every other fact, read `false()`.
 */
export function pmdMoments(call: string): string {
  const tests = [...call.matchAll(ARGUMENT)].flatMap(([, name = '']) => MOMENTS[name] ?? []);
  if (!call.startsWith('nitpicker:runsAt(') || tests.length === 0) {
    return 'false()';
  }
  const unit = 'self::MethodDeclaration or self::ConstructorDeclaration or self::Initializer';
  return `exists(ancestor-or-self::*[${unit}][1][${tests.join(' or ')}])`;
}
