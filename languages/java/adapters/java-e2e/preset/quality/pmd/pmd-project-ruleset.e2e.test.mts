import { rmSync } from 'node:fs';
import { afterAll, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../../shared/engine/engine-binary.mts';
import {
  engineFallbacks,
  engineNotices,
  engineSarifs,
  PROJECT_ROWS,
  projectRows,
  runPmd,
  type Build,
  type Setup,
  type Variant,
} from '../../../test-support/pmd/pmd-project-ruleset.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const engineAvailable = findEngine(process.env) !== undefined;
const NO_ENGINE =
  'the engine binary is what answers the project rules, so there is nothing to compare without it';
const variants: readonly [Variant, boolean, boolean][] = [
  ['answered', true, true],
  ['handback', false, true],
  ['relative', false, false],
  ['rejected', false, true],
  ['unparsed', true, true],
];
const FALLBACK = /^nitpicker: the engine did not run the PMD rules, PMD runs them: \S.*\n$/;
const builds: readonly Build[] = ['gradle', 'maven'];
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const maven = process.env['NITPICKER_MAVEN'] ?? 'mvn';

describe.skipIf(!enabled).each(builds)('a %s module with a project PMD ruleset', (build) => {
  const temporary: string[] = [];
  const setupOf = (variant: Variant): Setup => ({
    build,
    variant,
    command: build === 'maven' ? maven : gradle,
    temporary,
  });

  afterAll(() => {
    for (const directory of temporary) {
      rmSync(directory, { recursive: true, force: true });
    }
  });

  describe.each(variants)('the %s ruleset', (variant, routedThroughEngine, noticeWhenOff) => {
    it('reports the project rules from PMD when the engine is off', () => {
      const off = runPmd(setupOf(variant), { ...process.env, NITPICKER_ENGINE: 'off' });

      expect(projectRows(off.rows)).toEqual(PROJECT_ROWS[variant]);
      expect(engineSarifs(off.reports)).toEqual([]);
      expect(engineFallbacks(off.reports)).toEqual([]);
      expect(engineNotices(off.reports)).toHaveLength(noticeWhenOff ? 1 : 0);
    }, 180_000);

    it('reports the same project rows with the engine on, by the route the ruleset allows', (context) => {
      context.skip(!engineAvailable, NO_ENGINE);
      const on = runPmd(setupOf(variant), process.env);

      expect(projectRows(on.rows)).toEqual(PROJECT_ROWS[variant]);
      expect(engineSarifs(on.reports)).toHaveLength(routedThroughEngine ? 1 : 0);
      expect(engineNotices(on.reports)).toEqual([]);
      const fallbacks = engineFallbacks(on.reports);
      expect(fallbacks).toHaveLength(routedThroughEngine ? 0 : 1);
      expect(fallbacks.every((line) => FALLBACK.test(line))).toBe(true);
    }, 180_000);
  });
});
