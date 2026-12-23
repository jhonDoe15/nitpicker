import { outerClass as untypedOuterClass } from '../../../ingest/class-names.mts';
import type { CouplingEdge } from '../../metrics/java-coupling-types.mts';
import { appendAll } from '../../../../../shared/lists/lists.mts';

export type UsageProject = {
  readonly qualifier: string;
  readonly classes: readonly string[];
  readonly mainEdges: readonly CouplingEdge[];
};

export type Resolve = (target: string, qualifier: string) => string | undefined;

export type Usages = {
  readonly production: Set<string>;
  readonly wired: Set<string>;
  readonly applications: Set<string>;
};

const outerClass: (className: string) => string = untypedOuterClass;

const ANNOTATION_TYPE = 'java.lang.annotation.Annotation';
const APPLICATION = 'org.springframework.boot.autoconfigure.SpringBootApplication';
const WIRING_ANNOTATIONS = new Set([
  'org.springframework.stereotype.Component',
  'org.springframework.stereotype.Service',
  'org.springframework.stereotype.Repository',
  'org.springframework.stereotype.Controller',
  'org.springframework.web.bind.annotation.RestController',
  'org.springframework.web.bind.annotation.ControllerAdvice',
  'org.springframework.web.bind.annotation.RestControllerAdvice',
  'org.springframework.context.annotation.Configuration',
  APPLICATION,
  'org.springframework.boot.autoconfigure.AutoConfiguration',
  'org.springframework.boot.context.properties.ConfigurationProperties',
  'org.springframework.cloud.openfeign.FeignClient',
  'jakarta.persistence.Entity',
  'jakarta.persistence.Embeddable',
  'jakarta.persistence.MappedSuperclass',
  'jakarta.persistence.Converter',
  'javax.persistence.Entity',
  'javax.persistence.Embeddable',
  'javax.persistence.MappedSuperclass',
  'javax.persistence.Converter',
  'jakarta.inject.Named',
  'jakarta.inject.Singleton',
  'javax.inject.Named',
  'javax.inject.Singleton',
  'jakarta.ws.rs.Path',
  'javax.ws.rs.Path',
  'jakarta.ws.rs.ApplicationPath',
  'javax.ws.rs.ApplicationPath',
  'jakarta.ws.rs.ext.Provider',
  'javax.ws.rs.ext.Provider',
  'jakarta.interceptor.Interceptor',
  'jakarta.decorator.Decorator',
  'jakarta.annotation.ManagedBean',
  'io.micronaut.http.annotation.Controller',
  'io.micronaut.http.client.annotation.Client',
  'io.micronaut.context.annotation.Factory',
  'io.micronaut.context.annotation.ConfigurationProperties',
  'io.micronaut.context.annotation.Context',
  'io.micronaut.context.annotation.Prototype',
  'io.micronaut.context.annotation.Bean',
  'io.micronaut.context.annotation.EachProperty',
  'io.micronaut.context.annotation.EachBean',
  'io.micronaut.http.annotation.ServerFilter',
  'io.micronaut.http.annotation.ClientFilter',
  'io.micronaut.http.annotation.Filter',
  'io.micronaut.websocket.annotation.ServerWebSocket',
  'io.micronaut.websocket.annotation.ClientWebSocket',
  'org.springframework.boot.SpringBootConfiguration',
  'org.springframework.boot.jackson.JsonComponent',
  'org.springframework.boot.jackson.JacksonComponent',
  'org.springframework.context.annotation.Bean',
  'org.springframework.context.event.EventListener',
  'org.springframework.transaction.event.TransactionalEventListener',
  'org.springframework.scheduling.annotation.Scheduled',
  'org.springframework.scheduling.annotation.Schedules',
  'org.springframework.messaging.handler.annotation.MessageMapping',
  'org.springframework.integration.annotation.ServiceActivator',
  'org.springframework.cloud.stream.annotation.StreamListener',
  'org.eclipse.microprofile.rest.client.inject.RegisterRestClient',
  'org.eclipse.microprofile.config.inject.ConfigProperties',
  'org.eclipse.microprofile.reactive.messaging.Incoming',
  'org.eclipse.microprofile.reactive.messaging.Outgoing',
  'org.eclipse.microprofile.graphql.GraphQLApi',
  'io.smallrye.config.ConfigMapping',
  'io.quarkus.scheduler.Scheduled',
  'io.quarkus.runtime.Startup',
  'io.quarkus.runtime.annotations.QuarkusMain',
  'io.quarkus.arc.Unremovable',
  'jakarta.enterprise.event.Observes',
  'jakarta.enterprise.event.ObservesAsync',
  'javax.enterprise.event.Observes',
  'jakarta.ejb.Schedule',
  'javax.ejb.Schedule',
  'play.mvc.Controller',
  'play.jobs.Job',
  'play.jobs.On',
  'play.jobs.Every',
  'play.jobs.OnApplicationStart',
  'play.jobs.OnApplicationStop',
]);
const WIRING_PATTERNS = [
  /^org\.springframework\.boot\.actuate\.endpoint\.(?:\w+\.)*\w*(?:Endpoint|Extension)$/u,
  /^(?:jakarta|javax)\.servlet\.annotation\.Web(?:Servlet|Filter|Listener)$/u,
  /^(?:jakarta|javax)\.websocket\.server\.ServerEndpoint$/u,
  /^(?:jakarta|javax)\.ejb\.(?:Stateless|Stateful|Singleton|MessageDriven|Startup)$/u,
  /^(?:jakarta|javax)\.enterprise\.context\.(?:\w+Scoped|Dependent)$/u,
  /^org\.springframework\.data\.(?:\w+\.)*\w*Repository$/u,
  /^org\.springframework\.(?:kafka|amqp\.rabbit|jms|pulsar)\.annotation\.\w+(?:Listener|Handler)$/u,
  /^io\.awspring\.cloud\.\w+\.annotation\.\w+Listener$/u,
  /^io\.micronaut\.(?:\w+\.)*annotation\.(?:\w+Listener|Scheduled)$/u,
  /^org\.eclipse\.microprofile\.health\.(?:Liveness|Readiness|Startup)$/u,
];

function isWiring(target: string): boolean {
  return WIRING_ANNOTATIONS.has(target) || WIRING_PATTERNS.some((pattern) => pattern.test(target));
}

function grownWiring(candidates: readonly CouplingEdge[]): Set<string> {
  const wiring = new Set<string>();
  const pending = candidates.filter(({ target }) => isWiring(target)).map(({ source }) => source);
  for (const annotation of pending) {
    if (!wiring.has(annotation)) {
      wiring.add(annotation);
      appendAll(
        pending,
        candidates.filter(({ target }) => target === annotation).map(({ source }) => source),
      );
    }
  }
  return wiring;
}

function metaWiring(metas: ReadonlyMap<string, readonly string[]>): Set<string> {
  const wiring = new Set<string>();
  Array.from(metas.keys()).some(() => {
    const grown = [...metas]
      .filter(
        ([annotation, parents]) =>
          !wiring.has(annotation) &&
          parents.some((parent) => isWiring(parent) || wiring.has(parent)),
      )
      .map(([annotation]) => annotation);
    for (const annotation of grown) {
      wiring.add(annotation);
    }
    return grown.length === 0;
  });
  return wiring;
}

function wiringAnnotations(
  edges: readonly CouplingEdge[],
  owned: ReadonlySet<string>,
  metas: ReadonlyMap<string, readonly string[]>,
): (target: string) => boolean {
  const annotations = new Set(
    edges
      .filter(({ source, target }) => target === ANNOTATION_TYPE && owned.has(source))
      .map(({ source }) => source),
  );
  const wiring = grownWiring(edges.filter(({ source }) => annotations.has(source)));
  const external = metaWiring(metas);
  return (target) => isWiring(target) || wiring.has(target) || external.has(target);
}

function ownedClasses(
  projects: readonly UsageProject[],
  edges: readonly CouplingEdge[],
): Set<string> {
  return new Set([
    ...projects.flatMap((project) => project.classes),
    ...edges.map(({ source }) => source),
  ]);
}

export function classKey(qualifier: string, className: string): string {
  return `${qualifier}\0${className}`;
}

export function mainUsages(
  projects: readonly UsageProject[],
  resolve: Resolve,
  metas: ReadonlyMap<string, readonly string[]> = new Map(),
): Usages {
  const production = new Set<string>();
  const wired = new Set<string>();
  const applications = new Set<string>();
  const edges = projects.flatMap(({ qualifier, mainEdges }) =>
    mainEdges.map((edge) => ({ ...edge, qualifier })),
  );
  const wires = wiringAnnotations(edges, ownedClasses(projects, edges), metas);
  for (const { source, target, qualifier } of edges) {
    const own = classKey(qualifier, outerClass(source));
    const used = resolve(target, qualifier);
    if (wires(target)) {
      wired.add(own);
    }
    if (target === APPLICATION) {
      applications.add(qualifier);
    }
    if (used !== undefined && used !== own) {
      production.add(used);
    }
  }
  return { production, wired, applications };
}
