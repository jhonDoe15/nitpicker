import type { ArchMessage } from './spring-arch-types.mts';

const ANY_SETTER = 'any-setter';
const SCOPE_AND_BEAN = 2;

function classLiterals(names: string): string {
  return names
    .split(', ')
    .map((name) => `${name}.class`)
    .join(', ');
}

function storing(op: string, where: string): string {
  if (op === '=') {
    return `assigning it to ${where}`;
  }
  return op === '[]'
    ? `writing it into an element of ${where}`
    : `passing it to ${where} with ${op}()`;
}

export const SPRING_ARCH_MESSAGES: Readonly<Record<string, ArchMessage | undefined>> = {
  'spring-layout': ({ simple, detail, root }) =>
    detail === ''
      ? `Put ${simple} in a feature package ${root}.<feature>: the root package ${root} holds only the application, @Configuration and @ConfigurationProperties classes.`
      : `Put ${simple} in the feature package it belongs to, ${root}.<feature>, which holds that feature's controller, service and repository together (pure utilities go to ${root}.shared); "${detail}" is a layer package.`,
  'spring-feature-boundary': ({ simple, detail, target, root }) =>
    `Have ${simple} use only the classes directly in ${target.rootPackage}, or move what both need to ${root}.shared: ${detail} is internal to that feature (${target.packageName}).`,
  'spring-shared-pure': ({ simple, detail, target, root }) =>
    detail === ''
      ? `Move ${simple} into the feature that owns it: ${root}.shared holds only pure utilities, not Spring beans or entities.`
      : `Move ${simple} into the package that uses it, or drop its use of ${detail}: ${root}.shared holds pure utilities and depends on no feature package such as ${target.rootPackage}.`,
  'spring-controller-repository': ({ simple, detail }) =>
    `Have ${simple} call a service that uses ${detail}: controllers call services only, not repositories or data access.`,
  'spring-controller-entity': ({ simple, detail }) => {
    const [method = '', ...rest] = detail.split(':');
    const entity = rest.join(':');
    return `Take and return a record (DTO) in ${simple}.${method} and map it in the service: the entity ${entity} stays out of controller signatures.`;
  },
  'spring-service-web': ({ simple, detail }) =>
    `Keep ${simple} free of web types: take and return plain values, throw a domain exception for errors, and map them to and from ${detail} in the controller or a @ControllerAdvice.`,
  'spring-controller-controller': ({ simple, detail }) =>
    `Move what ${simple} needs from ${detail} into a service both controllers call: a controller handles its own requests and does not hold another controller.`,
  'spring-repository-service': ({ simple, detail }) =>
    `Have the service call ${simple} and pass it what it needs from ${detail}: a repository only reads and writes data and depends on no service.`,
  'spring-scope-capture': ({ simple, detail }) => {
    const parts = detail.split(':');
    const [scope = '', bean = ''] = parts.slice(-SCOPE_AND_BEAN);
    const method = parts.slice(0, -SCOPE_AND_BEAN).join(':');
    const consumer = method === '' ? simple : `the bean ${simple}.${method}`;
    return `Inject ObjectProvider<${bean}> into ${consumer} and call getObject() per use, or give ${bean} a scoped proxy (proxyMode = ScopedProxyMode.TARGET_CLASS): a singleton gets one ${bean} when it is created, which fails outside a ${scope} and otherwise keeps the first ${scope}'s bean.`;
  },
  'ddd-aggregate-reference': ({ simple, detail }) =>
    `Refer to ${detail} by its identifier or an Association<${detail}, ID> in ${simple}: ${detail} is the root of another aggregate, and holding it lets one aggregate change another outside its consistency boundary.`,
  'ddd-foreign-entity': ({ simple, detail }) => {
    const [aggregate = '', ...rest] = detail.split(':');
    const entity = rest.join(':');
    return `Refer to ${aggregate} by its identifier in ${simple} instead of holding ${entity}: ${entity} belongs to the aggregate ${aggregate}, and an entity belongs to exactly one aggregate.`;
  },
  'ddd-value-object-reference': ({ simple, detail }) =>
    `Hold the identifier of ${detail} in ${simple}, not the object: a value object is compared by its values, and ${detail} is an entity with an identity and lifecycle of its own.`,
  'spring-request-state': ({ simple, detail }) => {
    const [field = '', op = '', label = ''] = detail.split(':');
    const shared = field.includes('.');
    const where = shared ? `the static field ${field}` : `${simple}.${field}`;
    const owner = shared
      ? 'a static field is shared by every request'
      : `${simple} is a singleton that every request shares`;
    return `Pass the request data from ${label} on through parameters and return values instead of ${storing(op, where)}: ${owner}, so request data kept there leaks between users and races between threads. Per-request data belongs in a @RequestScope bean, and a cache needs a size and an expiry (Spring Cache, Caffeine).`;
  },
  'spring-typed-request-field': ({ detail }) => {
    const [member = '', kind = '', handler = ''] = detail.split(':');
    return kind === ANY_SETTER
      ? `Declare the properties ${handler} accepts as typed fields instead of collecting unknown keys with @JsonAnySetter on ${member}: it takes any key and value a client sends, unvalidated.`
      : `Type ${member} with a record or an enum and validate it: ${handler} binds it from the request, and an Object, JsonNode or Map<String, Object> field, or a collection of those, skips validation and lets a client send any shape. A Map with typed values, such as Map<String, String>, is fine.`;
  },
  'spring-unmapped-exception': ({ simple, detail }) => {
    const [method = '', error = '', path = ''] = detail.split(':');
    const through = path === '' ? '' : ` (through ${path.split(',').join(', ')})`;
    return `Map ${error} to a status: ${simple}.${method} can throw it${through}, and no @ExceptionHandler, @ResponseStatus or ResponseStatusException maps it, so the client gets a 500. Add an @ExceptionHandler for it (or a base class) in a @RestControllerAdvice, or annotate it with @ResponseStatus. An exception fits a class that only signals a server fault.`;
  },
  'spring-test-placement': ({ simple }) =>
    `Run ${simple} as an integration test. Move it to an integration test source set or rename it ${simple.replace(/Tests?$/u, '')}IT for Maven Failsafe. Both options preserve package-private access. A package named integration, it or e2e also counts.`,
  'spring-test-context-too-wide': ({ simple, detail }) =>
    `Start ${simple} with @SpringJUnitConfig(classes = {${classLiterals(detail)}}) instead of @SpringBootTest, or create these classes with new: it takes nothing else from the application. Add to classes the configuration that turns on method security, transactions or caching if the test relies on it.`,
  'spring-no-dirties-context': ({ simple }) =>
    `Reset state in ${simple} itself, or test the class without a Spring context: @DirtiesContext rebuilds the context and slows the suite.`,
};
