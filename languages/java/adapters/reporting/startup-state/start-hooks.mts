import type { Member, OutlineType } from '../../../messages/java-members.mts';
import {
  annotationsOf,
  candidates,
  directSupertypes,
  memberHeader,
  typeHeader,
  type Annotation,
  type Names,
} from './java-type-names.mts';

/**
 * Which methods a framework runs exactly once, on its startup thread, before the application
 * serves anything. The answer is yes only on closed evidence: the method is a known lifecycle
 * hook, its bean is a singleton when the hook runs once per instance, it carries no annotation
 * that lets a framework call it again, and no code of the project calls it by name.
 */
export type HookFile = {
  readonly file: string;
  readonly clean: string;
  readonly names: Names;
};
export type Located = { readonly facts: HookFile; readonly type: OutlineType };
export type HookProject = {
  readonly types: ReadonlyMap<string, Located>;
  /** How many times each method name is called or referenced, in each file and in all of them. */
  readonly calls: ReadonlyMap<string, ReadonlyMap<string, number>>;
  readonly allCalls: ReadonlyMap<string, number>;
};

/** Whether a hook runs once per bean instance, so it runs once only for a singleton bean. */
type Hook = {
  readonly type: string;
  readonly methods: readonly string[];
  readonly perBean: boolean;
};

const HOOKS: readonly Hook[] = [
  {
    type: 'org.springframework.beans.factory.InitializingBean',
    methods: ['afterPropertiesSet'],
    perBean: true,
  },
  {
    type: 'org.springframework.beans.factory.SmartInitializingSingleton',
    methods: ['afterSingletonsInstantiated'],
    perBean: false,
  },
  { type: 'org.springframework.boot.CommandLineRunner', methods: ['run'], perBean: false },
  { type: 'org.springframework.boot.ApplicationRunner', methods: ['run'], perBean: false },
  ...['javax', 'jakarta'].map((root) => ({
    type: `${root}.servlet.ServletContextListener`,
    methods: ['contextInitialized'],
    perBean: false,
  })),
  {
    type: 'play.PlayPlugin',
    methods: ['onLoad', 'onConfigurationRead', 'onApplicationStart', 'afterApplicationStart'],
    perBean: false,
  },
];
const POST_CONSTRUCT = ['javax.annotation.PostConstruct', 'jakarta.annotation.PostConstruct'];
/** A Play job class with this annotation runs its job method once, when the application starts. */
const STARTUP_JOB = 'play.jobs.OnApplicationStart';
const JOB_METHODS = ['doJob', 'doJobWithResult'];
/** The job runs before the first request only when it is not asynchronous. */
const SYNCHRONOUS_JOB = new Set(['', '()', '(async=false)']);
/** Annotations that make a class a singleton bean. */
const SINGLETONS = new Set([
  ...['Component', 'Service', 'Repository', 'Controller'].map(
    (name) => `org.springframework.stereotype.${name}`,
  ),
  'org.springframework.context.annotation.Configuration',
  'org.springframework.web.bind.annotation.RestController',
  'org.springframework.web.bind.annotation.ControllerAdvice',
  'org.springframework.web.bind.annotation.RestControllerAdvice',
  'org.springframework.boot.autoconfigure.SpringBootApplication',
  ...['javax', 'jakarta'].flatMap((root) => [
    `${root}.enterprise.context.ApplicationScoped`,
    `${root}.inject.Singleton`,
    `${root}.ejb.Singleton`,
  ]),
]);
/**
 * Annotations, by simple name, that may give a class more than one instance, or create its one
 * instance lazily on a request thread.
 */
const SCOPED = /Scope|Scoped$|^(?:Dependent|Stateless|Stateful|MessageDriven|Path|Lazy)$/u;
const SINGLETON_SCOPE = /^\((?:value=|scopeName=)?(?:[\w$]+\.)*SCOPE_SINGLETON\)$/u;
const MAX_SUPERTYPE_DEPTH = 8;

/** Every qualified name a type may extend or implement, through the project's own types. */
function supertypesOf(project: HookProject, located: Located, depth = 0): string[] {
  const { facts, type } = located;
  return directSupertypes(typeHeader(facts.clean, type)).flatMap((name) => {
    const found = candidates(facts.names, name);
    const own = found.map((candidate) => project.types.get(candidate)).find(Boolean);
    return own === undefined || depth >= MAX_SUPERTYPE_DEPTH
      ? found
      : [...found, ...supertypesOf(project, own, depth + 1)];
  });
}

function isAny(annotation: Annotation, names: readonly string[] | ReadonlySet<string>): boolean {
  return annotation.qualified.some((name) => [...names].includes(name));
}

function mayHaveManyInstances(annotation: Annotation): boolean {
  const singletonScope =
    (annotation.simple === 'Scope' && SINGLETON_SCOPE.test(annotation.args)) ||
    (annotation.simple === 'ApplicationScoped' && isAny(annotation, SINGLETONS));
  return SCOPED.test(annotation.simple) && !singletonScope;
}

/** Whether the class is a bean with one instance: a singleton annotation and no other scope. */
function isSingletonBean(typeAnnotations: readonly Annotation[]): boolean {
  return (
    typeAnnotations.some((annotation) => isAny(annotation, SINGLETONS)) &&
    !typeAnnotations.some(mayHaveManyInstances)
  );
}

function isHookShape(project: HookProject, located: Located, member: Member): boolean {
  const { facts, type } = located;
  const name = String(member.name);
  const own = annotationsOf(memberHeader(facts.clean, member), facts.names);
  const onType = annotationsOf(typeHeader(facts.clean, type), facts.names);
  const job = onType.find((annotation) => isAny(annotation, [STARTUP_JOB]));
  const overridable = HOOKS.filter((hook) => hook.methods.includes(name));
  const supertypes = overridable.length > 0 ? supertypesOf(project, located) : [];
  const implemented = overridable.filter((hook) => supertypes.includes(hook.type));
  return (
    own.every(
      (annotation) => annotation.simple === 'Override' || isAny(annotation, POST_CONSTRUCT),
    ) &&
    !onType.some(mayHaveManyInstances) &&
    ((own.some((annotation) => isAny(annotation, POST_CONSTRUCT)) && isSingletonBean(onType)) ||
      (job !== undefined && JOB_METHODS.includes(name) && SYNCHRONOUS_JOB.has(job.args)) ||
      implemented.some((hook) => !hook.perBean || isSingletonBean(onType)))
  );
}

function isPrivate(clean: string, member: Member): boolean {
  return /\bprivate\b/u.test(memberHeader(clean, member));
}

/** Whether the method is a start hook that nothing but its framework calls. */
export function isStartHook(project: HookProject, located: Located, member: Member): boolean {
  const name = String(member.name);
  const { facts } = located;
  const callers = isPrivate(facts.clean, member) ? project.calls.get(facts.file) : project.allCalls;
  return (callers?.get(name) ?? 0) === 0 && isHookShape(project, located, member);
}
