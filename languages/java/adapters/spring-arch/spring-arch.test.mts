import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseAnalyzerReport as parseUntyped } from '../../../../core/diff/comparison/finding-schema.mts';
import { withoutRouteFields } from '../../../../core/exceptions/test-support/route-check.mts';
import { SPRING_ARCH_REPORT } from './spring-arch.mts';
import {
  type ArchFinding,
  type ArchResolve,
  type ArchViolation,
  readSpringArchFindings,
} from '../spring/__tests__/spring-arch-project.mts';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';

const { temporaryRoot } = useGitFixtures();

type Excepted = (rule: string, file: string | undefined) => boolean;

const parseAnalyzerReport: (
  report: object,
  language: string,
) => { findings: Record<string, unknown>[] } = parseUntyped;

const ROOT = 'com.shop';
function read(
  violations: readonly ArchViolation[],
  resolvePath: ArchResolve = (className) => `src/${className}.java`,
  isExcepted?: Excepted,
): ArchFinding[] {
  const reportRoot = temporaryRoot('nitpicker-spring-arch-');
  writeFileSync(
    path.join(reportRoot, SPRING_ARCH_REPORT),
    JSON.stringify({ root: ROOT, violations }),
  );
  return readSpringArchFindings(reportRoot, {
    resolvePath,
    ...(isExcepted === undefined ? {} : { isExcepted }),
  });
}

function violation(rule: string, className: string, detail = '', fileName = ''): ArchViolation {
  return { rule, className, fileName, detail };
}

function exceptionRoute(rule: string, file: string): string {
  return `If this is intended, add {"rule":"archunit/${rule}","paths":["${file}"],"reason":"..."} to "exceptions" in nitpicker.config.json.`;
}

describe('readSpringArchFindings messages', () => {
  it.each([
    [
      violation('spring-layout', 'com.shop.Helper'),
      'Put Helper in a feature package com.shop.<feature>: the root package com.shop holds only the application, @Configuration and @ConfigurationProperties classes.',
    ],
    [
      violation('spring-layout', 'com.shop.service.CustomerService', 'service'),
      'Put CustomerService in the feature package it belongs to, com.shop.<feature>, which holds that feature\'s controller, service and repository together (pure utilities go to com.shop.shared); "service" is a layer package.',
    ],
    [
      violation(
        'spring-feature-boundary',
        'com.shop.billing.Rules',
        'com.shop.catalog.internal.Formats',
      ),
      'Have Rules use only the classes directly in com.shop.catalog, or move what both need to com.shop.shared: Formats is internal to that feature (com.shop.catalog.internal).',
    ],
    [
      violation('spring-shared-pure', 'com.shop.shared.Slug'),
      'Move Slug into the feature that owns it: com.shop.shared holds only pure utilities, not Spring beans or entities.',
    ],
    [
      violation('spring-shared-pure', 'com.shop.shared.Slug', 'com.shop.orders.Total'),
      'Move Slug into the package that uses it, or drop its use of Total: com.shop.shared holds pure utilities and depends on no feature package such as com.shop.orders.',
    ],
    [
      violation(
        'spring-controller-repository',
        'com.shop.web.Ctrl',
        'com.shop.data.CustomerRepository',
      ),
      'Have Ctrl call a service that uses CustomerRepository: controllers call services only, not repositories or data access.',
    ],
    [
      violation('spring-controller-entity', 'com.shop.web.Ctrl', 'all:com.shop.data.Customer'),
      'Take and return a record (DTO) in Ctrl.all and map it in the service: the entity Customer stays out of controller signatures.',
    ],
    [
      violation('ddd-aggregate-reference', 'com.shop.orders.Order', 'com.shop.customers.Customer'),
      'Refer to Customer by its identifier or an Association<Customer, ID> in Order: Customer is the root of another aggregate, and holding it lets one aggregate change another outside its consistency boundary.',
    ],
    [
      violation(
        'ddd-foreign-entity',
        'com.shop.orders.Order',
        'com.shop.carts.Cart:com.shop.carts.LineItem',
      ),
      'Refer to Cart by its identifier in Order instead of holding LineItem: LineItem belongs to the aggregate Cart, and an entity belongs to exactly one aggregate.',
    ],
    [
      violation(
        'ddd-value-object-reference',
        'com.shop.orders.Address',
        'com.shop.customers.Customer',
      ),
      'Hold the identifier of Customer in Address, not the object: a value object is compared by its values, and Customer is an entity with an identity and lifecycle of its own.',
    ],
    [
      violation('spring-controller-controller', 'com.shop.web.Ctrl', 'com.shop.web.OtherCtrl'),
      'Move what Ctrl needs from OtherCtrl into a service both controllers call: a controller handles its own requests and does not hold another controller.',
    ],
    [
      violation('spring-repository-service', 'com.shop.data.Repo', 'com.shop.core.Pricing'),
      'Have the service call Repo and pass it what it needs from Pricing: a repository only reads and writes data and depends on no service.',
    ],
    [
      violation('spring-scope-capture', 'com.shop.core.Svc', 'request:com.shop.web.Cart'),
      "Inject ObjectProvider<Cart> into Svc and call getObject() per use, or give Cart a scoped proxy (proxyMode = ScopedProxyMode.TARGET_CLASS): a singleton gets one Cart when it is created, which fails outside a request and otherwise keeps the first request's bean.",
    ],
    [
      violation(
        'spring-scope-capture',
        'com.shop.core.Config',
        'pricing:session:com.shop.web.Cart',
      ),
      "Inject ObjectProvider<Cart> into the bean Config.pricing and call getObject() per use, or give Cart a scoped proxy (proxyMode = ScopedProxyMode.TARGET_CLASS): a singleton gets one Cart when it is created, which fails outside a session and otherwise keeps the first session's bean.",
    ],
    [
      violation(
        'spring-service-web',
        'com.shop.core.Svc',
        'org.springframework.web.server.ServerWebExchange',
      ),
      'Keep Svc free of web types: take and return plain values, throw a domain exception for errors, and map them to and from ServerWebExchange in the controller or a @ControllerAdvice.',
    ],
    [
      violation(
        'spring-request-state',
        'com.shop.orders.OrderService',
        'recent:add:OrderController.place(order)',
      ),
      'Pass the request data from OrderController.place(order) on through parameters and return values instead of passing it to OrderService.recent with add(): OrderService is a singleton that every request shares, so request data kept there leaks between users and races between threads. Per-request data belongs in a @RequestScope bean, and a cache needs a size and an expiry (Spring Cache, Caffeine).',
    ],
    [
      violation(
        'spring-request-state',
        'com.shop.orders.Holder',
        'attributes:=:RequestContextHolder.currentRequestAttributes()',
      ),
      'Pass the request data from RequestContextHolder.currentRequestAttributes() on through parameters and return values instead of assigning it to Holder.attributes: Holder is a singleton that every request shares, so request data kept there leaks between users and races between threads. Per-request data belongs in a @RequestScope bean, and a cache needs a size and an expiry (Spring Cache, Caffeine).',
    ],
    [
      violation(
        'spring-request-state',
        'com.shop.orders.OrderController',
        'OrderController.SEEN:[]:OrderController.place(id)',
      ),
      'Pass the request data from OrderController.place(id) on through parameters and return values instead of writing it into an element of the static field OrderController.SEEN: a static field is shared by every request, so request data kept there leaks between users and races between threads. Per-request data belongs in a @RequestScope bean, and a cache needs a size and an expiry (Spring Cache, Caffeine).',
    ],
    [
      violation(
        'spring-typed-request-field',
        'com.shop.orders.OrderController',
        'CreateOrder.attributes:field:OrderController.create',
      ),
      'Type CreateOrder.attributes with a record or an enum and validate it: OrderController.create binds it from the request, and an Object, JsonNode or Map<String, Object> field, or a collection of those, skips validation and lets a client send any shape. A Map with typed values, such as Map<String, String>, is fine.',
    ],
    [
      violation(
        'spring-typed-request-field',
        'com.shop.orders.Profile',
        'Profile.put:any-setter:ProfileController.update',
      ),
      'Declare the properties ProfileController.update accepts as typed fields instead of collecting unknown keys with @JsonAnySetter on Profile.put: it takes any key and value a client sends, unvalidated.',
    ],
    [
      violation(
        'spring-unmapped-exception',
        'com.shop.orders.OrderController',
        'find:OrderNotFound:OrderService.find,OrderStore.load',
      ),
      'Map OrderNotFound to a status: OrderController.find can throw it (through OrderService.find, OrderStore.load), and no @ExceptionHandler, @ResponseStatus or ResponseStatusException maps it, so the client gets a 500. Add an @ExceptionHandler for it (or a base class) in a @RestControllerAdvice, or annotate it with @ResponseStatus. An exception fits a class that only signals a server fault.',
    ],
    [
      violation(
        'spring-unmapped-exception',
        'com.shop.orders.OrderController',
        'cancel:OrderLocked:',
      ),
      'Map OrderLocked to a status: OrderController.cancel can throw it, and no @ExceptionHandler, @ResponseStatus or ResponseStatusException maps it, so the client gets a 500. Add an @ExceptionHandler for it (or a base class) in a @RestControllerAdvice, or annotate it with @ResponseStatus. An exception fits a class that only signals a server fault.',
    ],
    [
      violation('spring-test-placement', 'com.shop.orders.FlowTest'),
      'Run FlowTest as an integration test. Move it to an integration test source set or rename it FlowIT for Maven Failsafe. Both options preserve package-private access. A package named integration, it or e2e also counts.',
    ],
    [
      violation('spring-no-dirties-context', 'com.shop.orders.FlowTest'),
      'Reset state in FlowTest itself, or test the class without a Spring context: @DirtiesContext rebuilds the context and slows the suite.',
    ],
  ])('leads %j with the allowed form and ends with the exception route', (input, message) => {
    const [finding] = read([input]);

    expect(finding?.message).toBe(
      `${message} ${exceptionRoute(input.rule, String(finding?.path))}`,
    );
    expect(finding?.allowedForm).toBe(message);
    expect(finding?.rule).toBe(input.rule);
  });
});

describe('readSpringArchFindings findings', () => {
  it('reports one enforceable archunit finding per rule, class and detail at the class source file', () => {
    const findings = read([
      violation('spring-service-web', 'com.shop.core.Svc', 'a.Web'),
      violation('spring-service-web', 'com.shop.core.Svc', 'b.Web'),
      violation('spring-controller-entity', 'com.shop.web.Ctrl', 'all:com.shop.data.Customer'),
      violation('spring-layout', 'com.shop.Helper'),
    ]);

    expect(
      findings.map(({ tool, rule, path: file, identity, symbol, classification }) => ({
        tool,
        rule,
        file,
        identity,
        symbol,
        classification,
      })),
    ).toEqual([
      {
        tool: 'archunit',
        rule: 'spring-service-web',
        file: 'src/com.shop.core.Svc.java',
        identity: 'Svc|Web',
        symbol: 'Svc',
        classification: 'enforceable',
      },
      {
        tool: 'archunit',
        rule: 'spring-service-web',
        file: 'src/com.shop.core.Svc.java',
        identity: 'Svc|Web#2',
        symbol: 'Svc',
        classification: 'enforceable',
      },
      {
        tool: 'archunit',
        rule: 'spring-controller-entity',
        file: 'src/com.shop.web.Ctrl.java',
        identity: 'Ctrl|all:Customer',
        symbol: 'Ctrl',
        classification: 'enforceable',
      },
      {
        tool: 'archunit',
        rule: 'spring-layout',
        file: 'src/com.shop.Helper.java',
        identity: 'Helper',
        symbol: 'Helper',
        classification: 'enforceable',
      },
    ]);
    expect(withoutRouteFields(parseAnalyzerReport({ findings }, 'java').findings)).toEqual(
      findings,
    );
  });

  it('keys request state by its field, so another handler or operation reaching it keeps the finding', () => {
    function identities(detail: string): string[] {
      return read([
        violation('spring-request-state', 'com.shop.orders.OrderService', detail),
        violation('spring-request-state', 'com.shop.orders.OrderService', 'last:=:A.a(id)'),
      ]).map((finding) => finding.identity);
    }

    expect(identities('recent:add:A.a(id)')).toEqual(['OrderService|recent', 'OrderService|last']);
    expect(identities('recent:put:B.b(order)')).toEqual(identities('recent:add:A.a(id)'));
  });

  it('keys a typed request field by the field, so another handler reaching it keeps the finding', () => {
    function identities(detail: string): string[] {
      return read([
        violation('spring-typed-request-field', 'com.shop.orders.CreateOrder', detail),
      ]).map((finding) => finding.identity);
    }

    expect(identities('CreateOrder.attributes:field:OrderController.create')).toEqual([
      'CreateOrder|CreateOrder.attributes',
    ]);
    expect(identities('CreateOrder.attributes:field:BulkController.bulk')).toEqual(
      identities('CreateOrder.attributes:field:OrderController.create'),
    );
  });

  it('keys an unmapped exception by its handler and class, so another call path keeps the finding', () => {
    function identities(detail: string): string[] {
      return read([
        violation('spring-unmapped-exception', 'com.shop.orders.OrderController', detail),
      ]).map((finding) => finding.identity);
    }

    expect(identities('find:OrderNotFound:OrderService.find')).toEqual([
      'OrderController|find:OrderNotFound',
    ]);
    expect(identities('find:OrderNotFound:')).toEqual(
      identities('find:OrderNotFound:OrderService.find'),
    );
  });

  it('keeps the identity when the class and its dependency move to other packages', () => {
    function identity(className: string, detail: string): string[][] {
      return read([violation('spring-service-web', className, detail)]).map((finding) => [
        finding.identity,
        finding.symbol,
      ]);
    }

    expect(identity('com.shop.audit.AuditService', 'com.shop.web.AuditController')).toEqual(
      identity('com.shop.service.AuditService', 'com.shop.controller.AuditController'),
    );
  });

  it('numbers repeated findings per file, so same-named classes in other packages keep theirs', () => {
    function findings(withOrders: boolean): ArchFinding[] {
      return read([
        ...(withOrders
          ? [violation('spring-service-web', 'com.shop.orders.Mapper', 'a.web.Request')]
          : []),
        violation('spring-service-web', 'com.shop.billing.Mapper', 'b.web.Request'),
      ]).filter((finding) => finding.path === 'src/com.shop.billing.Mapper.java');
    }

    expect(findings(true).map((finding) => finding.identity)).toEqual(['Mapper|Request']);
    expect(findings(false)).toEqual(findings(true));
  });

  it('reports a feature boundary crossing once, as the layering rule it also breaks, unless that rule is excepted', () => {
    const violations = [
      violation(
        'spring-controller-repository',
        'com.shop.orders.OrderController',
        'com.shop.catalog.internal.CatalogRepository',
      ),
      violation(
        'spring-feature-boundary',
        'com.shop.orders.OrderController',
        'com.shop.catalog.internal.CatalogRepository',
      ),
    ];
    function rules(isExcepted?: Excepted): string[] {
      return read(violations, undefined, isExcepted).map((finding) => finding.rule);
    }

    expect(rules(undefined)).toEqual(['spring-controller-repository']);
    expect(
      rules(
        (rule, file) =>
          rule === 'archunit/spring-controller-repository' &&
          file === 'src/com.shop.orders.OrderController.java',
      ),
    ).toEqual(['spring-controller-repository', 'spring-feature-boundary']);
  });

  it('leaves out the context tests the shared integration-test rule accepts', () => {
    const placed = read(
      [
        'com.shop.orders.OrderControllerIT',
        'com.shop.orders.OrderIntegrationTest',
        'com.shop.orders.integration.OrderControllerTest',
        'com.shop.it.SliceTest',
        'com.shop.e2e.CheckoutTest',
        'com.shop.orders.OrderControllerTest',
        'com.shop.iterators.IteratorTest',
      ].map((className) => violation('spring-test-placement', className)),
    );

    expect(placed.map((finding) => finding.path)).toEqual([
      'src/com.shop.orders.OrderControllerTest.java',
      'src/com.shop.iterators.IteratorTest.java',
    ]);
  });

  it.each(['src/test/java', 'src/main/java', 'custom'])(
    'keeps the placement finding without evidence of a separate test source set in %s',
    (root) => {
      const file = `${root}/jobs/SweepJobTest.java`;
      const findings = read([violation('spring-test-placement', 'jobs.SweepJobTest')], () => file);

      expect(findings.map((finding) => finding.path)).toEqual([file]);
    },
  );

  it.each([
    'jobs/src/acceptanceTest/java/jobs/SweepJobTest.java',
    'src/integrationTest/kotlin/jobs/SweepJobTest.kt',
    'src/systemTest/groovy/jobs/SweepJobTest.groovy',
    'src/it/java/jobs/SweepJobTest.java',
    'src/e2e/java/jobs/SweepJobTest.java',
    String.raw`src\smoke\java\jobs\SweepJobTest.java`,
  ])('keeps only the dirties-context check in %s', (file) => {
    const findings = read(
      [
        violation('spring-test-placement', 'jobs.SweepJobTest'),
        violation('spring-no-dirties-context', 'jobs.SweepJobTest'),
      ],
      () => file,
    );

    expect(findings.map((finding) => finding.rule)).toEqual(['spring-no-dirties-context']);
  });

  it('leaves the layout and test placement of a demonstration module alone, and its other rules', () => {
    const reportRoot = temporaryRoot('nitpicker-spring-arch-demo-');
    const violations = [
      violation('spring-layout', 'com.shop.HelloController'),
      violation('spring-test-placement', 'com.shop.HelloTest'),
      violation(
        'spring-controller-repository',
        'com.shop.web.HelloController',
        'com.shop.data.Repo',
      ),
    ];
    writeFileSync(
      path.join(reportRoot, SPRING_ARCH_REPORT),
      JSON.stringify({ root: ROOT, violations }),
    );
    const rules = (demoModule: boolean) =>
      readSpringArchFindings(reportRoot, {
        resolvePath: (className) => `src/${className}.java`,
        demoModule,
      }).map((finding) => finding.rule);

    expect(rules(true)).toEqual(['spring-controller-repository']);
    expect(rules(false)).toEqual([
      'spring-layout',
      'spring-test-placement',
      'spring-controller-repository',
    ]);
  });

  it('reports a layer package once, on its first file, and keeps each package and root class apart', () => {
    const findings = read([
      violation('spring-layout', 'com.shop.model.Order', 'model'),
      violation('spring-layout', 'com.shop.model.Customer', 'model'),
      violation('spring-layout', 'com.shop.model.items.Item', 'model'),
      violation('spring-layout', 'com.shop.model.Address', 'model'),
      violation('spring-layout', 'com.shop.service.OrderService', 'service'),
      violation('spring-layout', 'com.shop.Helper'),
      violation('spring-layout', 'com.shop.Other'),
    ]);

    expect(findings.map(({ path: file, identity, symbol }) => [file, identity, symbol])).toEqual([
      ['src/com.shop.model.Address.java', 'model', 'Address'],
      ['src/com.shop.service.OrderService.java', 'service', 'OrderService'],
      ['src/com.shop.Helper.java', 'Helper', 'Helper'],
      ['src/com.shop.Other.java', 'Other', 'Other'],
    ]);
    expect(findings[0]?.allowedForm).toBe(
      'Move the 4 classes under com.shop.model (Address, Customer, Order and 1 more) into the feature packages they belong to, com.shop.<feature>, each holding that feature\'s controller, service and repository together (pure utilities go to com.shop.shared); "model" is a layer package.',
    );
    expect(findings[1]?.allowedForm).toContain(
      'Put OrderService in the feature package it belongs to',
    );
  });

  it('counts a layer package without excepted or unresolved classes, and same-named classes apart', () => {
    const excepted = (rule: string, file: string | undefined) =>
      rule === 'archunit/spring-layout' && file === 'src/com.shop.model.Address.java';
    const findings = read(
      [
        violation('spring-layout', 'com.shop.model.Address', 'model'),
        violation('spring-layout', 'com.shop.model.a.Item', 'model'),
        violation('spring-layout', 'com.shop.model.b.Item', 'model'),
        violation('spring-layout', 'com.shop.model.AGone', 'model'),
      ],
      (className) => (className.endsWith('Gone') ? undefined : `src/${className}.java`),
      excepted,
    );

    expect(
      findings.map(({ path: file, allowedForm }) => [file, allowedForm.split(') ')[0]]),
    ).toEqual([
      ['src/com.shop.model.a.Item.java', 'Move the 2 classes under com.shop.model (Item, Item'],
    ]);
  });

  it('asks the resolver for the file name the class was compiled from, or none', () => {
    const asked: unknown[] = [];
    read(
      [
        violation('spring-layout', 'com.shop.Helper', '', 'Helper.kt'),
        violation('spring-layout', 'com.shop.Other'),
      ],
      (className, fileName) => {
        asked.push([className, fileName]);
        return undefined;
      },
    );

    expect(asked).toEqual([
      ['com.shop.Helper', 'Helper.kt'],
      ['com.shop.Other', undefined],
    ]);
  });

  it('skips a class whose source file cannot be found', () => {
    expect(read([violation('spring-layout', 'com.shop.Helper')], () => undefined)).toEqual([]);
  });

  it('fails on a rule it does not know, so a stale report is never half read', () => {
    expect(() => read([violation('spring-made-up', 'com.shop.Helper')])).toThrow(
      'Unknown Spring architecture rule spring-made-up in spring-arch.json',
    );
  });

  it('fails when the report is missing', () => {
    const reportRoot = temporaryRoot('nitpicker-spring-arch-');

    expect(() => readSpringArchFindings(reportRoot, { resolvePath: () => 'x' })).toThrow(
      'The Spring architecture report spring-arch.json is missing',
    );
  });
});
