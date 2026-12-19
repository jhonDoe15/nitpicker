import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { INIT_SCRIPT } from '../../catalog/java-build.mts';
import { writeSpringRoles } from '../../catalog/settings/spring-roles.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import { assigned } from './test-support/views/assigned.mts';
import {
  skipWithoutSpringArchEngine,
  springArchEngineMissing,
  springArchRanOnEngine,
} from '../../builds/spring-arch/test-support/spring-arch-paths.mts';

const enabled = process.env['NITPICKER_KOTLIN_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const fixture = path.resolve(import.meta.dirname, '../fixtures/spring-arch-kotlin-project');

const ROLES = { controller: ['shop.wiring.Endpoint'], repository: ['shop.wiring.Store'] };

const EXPECTED = [
  'contract-infrastructure-type shop.accounts.AccountHandler feature|transport|view:org.springframework.http.ResponseEntity AccountWeb.kt',
  'contract-infrastructure-type shop.accounts.AccountResource controller|persistence|export:java.sql.ResultSet AccountWeb.kt',
  'contract-infrastructure-type shop.accounts.AccountService service|persistence|rows:java.sql.ResultSet AccountService.kt',
  'contract-infrastructure-type shop.accounts.AccountServiceKt feature|persistence|connect:java.sql.Connection AccountService.kt',
  'contract-infrastructure-type shop.accounts.AccountServiceKt feature|persistence|connect:javax.sql.DataSource AccountService.kt',
  'ddd-aggregate-reference shop.sales.Order shop.sales.Customer Sales.kt',
  'ddd-foreign-entity shop.sales.Order shop.sales.Cart:shop.sales.CartLine Sales.kt',
  'ddd-value-object-reference shop.sales.Receipt shop.sales.Order Sales.kt',
  'spring-controller-controller shop.carts.CartController shop.orders.OrderController CartController.kt',
  'spring-controller-controller shop.wiring.HealthController shop.wiring.StatusEndpoint Wiring.kt',
  'spring-controller-entity shop.orders.OrderController all:shop.orders.Order OrderController.kt',
  'spring-controller-repository shop.customers.CustomerReport org.springframework.jdbc.core.JdbcTemplate CustomerReport.kt',
  'spring-controller-repository shop.orders.OrderController shop.orders.OrderRepository OrderController.kt',
  'spring-controller-repository shop.wiring.StatusEndpoint shop.wiring.AuditStore Wiring.kt',
  'spring-feature-boundary shop.billing.BillingService shop.orders.internal.Audit BillingService.kt',
  'spring-layout shop.Helper  Helper.kt',
  'spring-layout shop.application.service.PayService application PayService.kt',
  'spring-layout shop.domain.model.Payment domain Payment.kt',
  'spring-layout shop.service.Legacy service Legacy.kt',
  'spring-no-dirties-context shop.OrderFlowTest  OrderFlowTest.kt',
  'spring-repository-service shop.carts.CartRepository shop.carts.CartService CartController.kt',
  'spring-repository-service shop.wiring.AuditStore shop.wiring.WiringService Wiring.kt',
  'spring-request-state shop.requests.AttributesHolder attributes:=:RequestContextHolder.currentRequestAttributes() Visits.kt',
  'spring-request-state shop.requests.VisitController Registry.seen:add:VisitController.register(page) Visits.kt',
  'spring-request-state shop.requests.VisitController VisitController.SEEN:add:VisitController.audit(trace) Visits.kt',
  'spring-request-state shop.requests.VisitController byId:put:VisitController.importAll(all) Visits.kt',
  'spring-request-state shop.requests.VisitController current:=:VisitController.show(id) Visits.kt',
  'spring-request-state shop.requests.VisitController last:put:VisitController.create(visit) Visits.kt',
  'spring-request-state shop.requests.VisitLog recent:add:VisitController.delegate(visit) Visits.kt',
  'spring-scope-capture shop.carts.CartConfig pricing:request:shop.carts.Basket CartConfig.kt',
  'spring-scope-capture shop.carts.CartService request:shop.carts.Basket CartService.kt',
  'spring-scope-capture shop.wiring.WiringService request:shop.wiring.Badge Wiring.kt',
  'spring-scope-capture shop.wiring.WiringService request:shop.wiring.Visit Wiring.kt',
  'spring-service-web shop.billing.BillingService org.springframework.http.ResponseEntity BillingService.kt',
  'spring-service-web shop.billing.Refunds org.springframework.web.server.ResponseStatusException Refunds.kt',
  'spring-service-web shop.billing.Refunds org.springframework.web.server.ServerWebExchange Refunds.kt',
  'spring-shared-pure shop.shared.Totals shop.orders.OrderDto Totals.kt',
  'spring-test-placement shop.OrderFlowTest  OrderFlowTest.kt',
  'spring-test-placement shop.orders.OrderControllerIT  OrderControllerIT.kt',
  'spring-typed-request-field shop.intake.ChatMessage ChatMessage.meta:field:IntakeController.chat Intake.kt',
  'spring-typed-request-field shop.intake.CreateOrder CreateOrder.attributes:field:IntakeController.create Intake.kt',
  'spring-typed-request-field shop.intake.CreateOrder CreateOrder.payload:field:IntakeController.create Intake.kt',
  'spring-typed-request-field shop.intake.Freeform Freeform.points:field:IntakeController.shapes Intake.kt',
  'spring-typed-request-field shop.intake.OrderLine OrderLine.options:field:IntakeController.create Intake.kt',
  'spring-typed-request-field shop.intake.Profile Profile.put:any-setter:IntakeController.profile Intake.kt',
  'spring-unmapped-exception shop.returns.ReturnController show:ReturnNotFound:ReturnService.find Returns.kt',
];

describe.skipIf(!enabled)(
  'Spring architecture rules on a Kotlin Spring project on the engine',
  () => {
    let projectRoot: string;

    beforeAll(() => {
      if (springArchEngineMissing(process.env)) {
        return;
      }
      projectRoot = path.join(
        mkdtempSync(path.join(tmpdir(), 'nitpicker-kotlin-spring-arch-')),
        'shop',
      );
      cpSync(fixture, projectRoot, { recursive: true });
      const roles = writeSpringRoles(ROLES, path.dirname(projectRoot));
      const result = spawnSync(
        gradle,
        [
          '--console=plain',
          '--quiet',
          '-I',
          INIT_SCRIPT,
          `-Pnitpicker.spring.roles=${assigned(roles, 'roles file')}`,
          'nitpickerSpringArch',
        ],
        { cwd: projectRoot, encoding: 'utf8', timeout: 170_000, env: process.env },
      );
      if (result.status !== 0) {
        throw new Error(`Gradle failed: ${result.stderr}`);
      }
    });

    afterAll(() => {
      if (typeof projectRoot === 'string') {
        rmSync(path.dirname(projectRoot), { recursive: true, force: true });
      }
    });

    it('reports Kotlin classes against their .kt files, leaving out accessors and web entry points', (context) => {
      skipWithoutSpringArchEngine(context, process.env);
      const report = parseJson(
        readFileSync(path.join(projectRoot, 'build', 'nitpicker', 'spring-arch.json'), 'utf8'),
      );

      expect(springArchRanOnEngine(path.join(projectRoot, 'build', 'nitpicker'))).toBe(true);
      expect(fieldOf(report, 'root')).toBe('shop');
      expect(
        listOf(fieldOf(report, 'violations')).map((violation) =>
          ['rule', 'className', 'detail', 'fileName']
            .map((key) => textOf(fieldOf(violation, key)))
            .join(' '),
        ),
      ).toEqual(EXPECTED);
    });
  },
);
