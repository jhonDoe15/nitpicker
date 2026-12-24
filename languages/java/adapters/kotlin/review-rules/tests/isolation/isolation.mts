import { NETWORK_RULE } from '../../../../../catalog/rules/review-rule-names.mts';
import { CLOCK_RULE, RANDOM_RULE } from '../../../../../catalog/kotlin/rules/review-rule-names.mts';
import type { Span, TestScanned } from '../typed/discovery-types.mts';
import type { Report } from '../typed/report-types.mts';
import { clockReads, isFaked } from './clock/clock-reads.mts';
import { fillsFixture } from './clock/fixture-fill.mts';
import { isMeasuring } from './clock/measuring.mts';
import { networkCalls } from './network/network-calls.mts';
import { randomDraws } from './random/random-draws.mts';
import { reportOf } from './report.mts';

export { NETWORK_RULE };

const CLOCK = {
  rule: CLOCK_RULE,
  message:
    'This test reads the real clock, so its result depends on when it runs. Pass a fixed time in: a Clock.fixed(...) the subject takes, now(clock) with that clock, or a fixed Instant. An Instant that only marks presence (setDeletedAt(Instant.now())), bases relative values or feeds Clock.fixed is allowed, and so is measuring elapsed time or a polling deadline: System.nanoTime() or TimeSource.Monotonic, a start time subtracted later, or now() compared in a loop.',
};
const RANDOM = {
  rule: RANDOM_RULE,
  message:
    'This test draws unseeded random values, so it can pass on one run and fail on the next. Use fixed values, or a seeded generator the subject takes: Random(42), list.random(random) or shuffled(random). Compare a fixed UUID (UUID.fromString(...)), not UUID.randomUUID().',
};
const NETWORK = {
  rule: NETWORK_RULE,
  message:
    'This unit test calls a real remote host, so it fails without the network and depends on that service. Give the subject a fake client, or point it at a local stub: MockWebServer, WireMock or MockRestServiceServer on localhost, or a Ktor MockEngine. A test that needs the real service is an integration test: an IT class, an integration source set or @SpringBootTest.',
};

export function isolationReports(
  scanned: TestScanned,
  { network, tests = [] }: { network: boolean; tests?: Span[] } = { network: true },
): Report[] {
  const clock = isFaked(scanned)
    ? []
    : clockReads(scanned).filter(
        (read) => !(isMeasuring(scanned, read) || fillsFixture(scanned, read, tests)),
      );
  return [
    ...clock.map((hit) => reportOf(scanned, CLOCK, hit)),
    ...randomDraws(scanned).map((hit) => reportOf(scanned, RANDOM, hit)),
    ...(network ? networkCalls(scanned) : []).map((hit) => reportOf(scanned, NETWORK, hit)),
  ];
}
