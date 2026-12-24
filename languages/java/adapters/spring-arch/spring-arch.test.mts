import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseAnalyzerReport as parseUntyped } from '../../../../core/diff/comparison/finding-schema.mts';
import { withoutRouteFields } from '../../../../core/exceptions/test-support/route-check.mts';
import { SPRING_ARCH_REPORT } from './spring-arch.mts';
import {
  type ArchFinding,
  readSpringArchFindings,
} from '../spring/__tests__/spring-arch-project.mts';
import { type Excepted, ROOT, read, violation } from './__tests__/arch-read.mts';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';

const { temporaryRoot } = useGitFixtures();

const parseAnalyzerReport: (
  report: object,
  language: string,
) => { findings: Record<string, unknown>[] } = parseUntyped;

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
    expect(findings[1]?.allowedForm).toBe(
      'Put OrderService in the feature package it belongs to, com.shop.<feature>, which holds that feature\'s controller, service and repository together (pure utilities go to com.shop.shared); "service" is a layer package.',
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

    expect(() =>
      readSpringArchFindings(reportRoot, { resolvePath: () => 'x', demoModule: false }),
    ).toThrow('The Spring architecture report spring-arch.json is missing');
  });
});

describe('readSpringArchFindings on an incomplete report', () => {
  it('drops a violation whose class has no source file and reads a report without a root package', () => {
    const reportRoot = temporaryRoot('nitpicker-spring-arch-');
    writeFileSync(
      path.join(reportRoot, SPRING_ARCH_REPORT),
      JSON.stringify({
        violations: [violation('spring-layout', 'Helper'), violation('spring-layout', 'Gone')],
      }),
    );

    expect(
      readSpringArchFindings(reportRoot, {
        resolvePath: (className) => (className === 'Gone' ? undefined : `src/${className}.java`),
        demoModule: false,
      }).map(({ path: file, symbol }) => [file, symbol]),
    ).toEqual([['src/Helper.java', 'Helper']]);
  });
});
