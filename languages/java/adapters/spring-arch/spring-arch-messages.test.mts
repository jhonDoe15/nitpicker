import { describe, expect, it } from 'vitest';
import { exceptionRoute, read, violation } from './test-support/arch-read.mts';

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
