import { ChildProcess } from 'node:child_process';
import { chmodSync, existsSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  createReuseProjects,
  JAVA_ROOT,
  SINGLE_PROJECT,
} from '../../../adapters/reuse/test-support/reuse-projects.mts';
import { javaPolicyOf } from '../../../adapters/typed/java-values.mts';
import { pause } from '../../../../../shared/engine/module/session/session-launch.mts';
import {
  computeReusePart,
  startReuseAhead,
  stopReuseAhead,
  takeReuseAhead,
  reviewRulesAhead,
} from '../reuse-ahead.mts';
import {
  claimPlannedReuse,
  claimPlannedReview,
  startPlannedReuse,
  startPlannedReview,
} from '../planned/planned-runs.mts';
import { pollsWhile, started, STATUS_FILE } from '../reuse-files.mts';
import { reuseRequest, reviewRequest } from '../reuse-request.mts';
import { reviewRuleFindings } from '../../typed/source-rules.mts';

const { project } = createReuseProjects();

const CLEAN = `package shop;

public class NAME {
  private static String clean(String value) {
    return value.trim().toLowerCase();
  }
  public String label(String value) { return clean(value); }
}
`;

function shop(): string {
  return project({
    [`${JAVA_ROOT}/shop/Rules.java`]: CLEAN.replace('NAME', 'Rules'),
    [`${JAVA_ROOT}/shop/Copy.java`]: CLEAN.replace('NAME', 'Copy'),
  });
}

function requestFor(root: string, policy: Record<string, unknown> = {}): string {
  return reuseRequest(root, {
    projects: SINGLE_PROJECT,
    kotlin: false,
    policy: javaPolicyOf(policy),
  });
}

function startedFolder(start: () => void): string {
  const added = vi.spyOn(started, 'add');
  start();
  const folder = added.mock.calls[0]?.[1].folder ?? '';
  added.mockRestore();
  return folder;
}

function finished(folder: string): void {
  const status = path.join(folder, STATUS_FILE);
  for (const milliseconds of pollsWhile(() => !existsSync(status), 50)) {
    pause(milliseconds);
  }
}

function planned(root: string) {
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-plan-'));
  const planFile = path.join(folder, 'plan.json');
  const key = `planned:${folder}`;
  const inputs = { projectRoot: root, kotlin: false, policy: {} };
  return { key, planFile, start: () => startPlannedReuse({ key, planFile }, inputs) };
}

afterEach(() => {
  stopReuseAhead();
  vi.unstubAllEnvs();
  vi.restoreAllMocks();
});

describe('the reuse step run by the engine', () => {
  it.each([
    ['a baseline', { baseline: { snapshot: 'head' }, baselineRoot: 'BASE' }],
    ['generated sources analyzed', { analyzeGeneratedSources: true }],
    ['every source excluded', { exclude: ['**/*.java'] }],
  ])('answers as the run in-process with %s', (_case, policy) => {
    const root = shop();
    const request = requestFor(root, {
      ...policy,
      ...('baselineRoot' in policy ? { baselineRoot: shop() } : {}),
    });

    startReuseAhead(request);

    expect(takeReuseAhead(request)).toEqual(computeReusePart(request));
  });

  it('gives nothing when its answer cannot be read', () => {
    const request = requestFor(shop());
    const folder = startedFolder(() => startReuseAhead(request));
    finished(folder);
    writeFileSync(path.join(folder, 'reuse.jsonl'), 'not an answer\n');

    expect(takeReuseAhead(request)).toBeUndefined();
  });

  it('gives nothing when the engine cannot be run', () => {
    const binary = path.join(mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-')), 'engine');
    writeFileSync(binary, 'not a program');
    chmodSync(binary, 0o644);
    vi.stubEnv('NITPICKER_ENGINE', binary);
    const request = requestFor(shop());

    startReuseAhead(request);

    expect(takeReuseAhead(request)).toBeUndefined();
  });
});

describe('the source rules run by the engine', () => {
  const TEST = `package shop;

import org.junit.jupiter.api.Test;
import org.springframework.boot.test.context.SpringBootTest;

@SpringBootTest
class RulesTest {
  private static final String PREFIX = "shop-";

  @Test
  void first() { new Rules().label(PREFIX + "a"); }

  @Test
  void second() { new Rules().label(PREFIX + "a"); }
}
`;
  const RULES = `package shop;

public class Rules {
  static final String PREFIX = "shop-";

  int sum(int count) { return count == 0 ? 0 : count + sum(count - 1); }

  String label(String value) {
    if (value.startsWith("x")) { return value.substring(1); }
    return value;
  }
}
`;

  it('gives the findings the run in-process gives', () => {
    const root = project({
      [`${JAVA_ROOT}/shop/Rules.java`]: RULES,
      'src/test/java/shop/RulesTest.java': TEST,
      'src/test/java/shop/OtherTest.java': TEST.replace('RulesTest', 'OtherTest'),
    });
    const inputs = {
      projects: [
        {
          reportRoot: path.join(root, 'report'),
          qualifier: '',
          sourceRoots: [JAVA_ROOT],
          testSourceRoots: ['src/test/java'],
        },
      ],
      kotlin: false,
      policy: {},
    };
    const request = reviewRequest(root, inputs) ?? '';
    const computed: unknown[] = [];

    const added = vi.spyOn(started, 'add');
    startReuseAhead(request);
    const ahead = reviewRulesAhead(root, inputs, () => {
      computed.push(root);
      return [];
    });

    expect({ kind: added.mock.calls[0]?.[1].kind, computed, ahead }).toEqual({
      kind: 'engine',
      computed: [],
      ahead: reviewRuleFindings(root, inputs),
    });
    expect(ahead).toHaveLength(1);
  });

  function reviewed(files: Record<string, string>) {
    const root = project(files);
    const inputs = {
      projects: [
        {
          reportRoot: path.join(root, 'report'),
          qualifier: '',
          sourceRoots: [JAVA_ROOT],
          testSourceRoots: ['src/test/java'],
        },
      ],
      kotlin: false,
      policy: {},
    };
    return { root, inputs, request: reviewRequest(root, inputs) ?? '' };
  }

  function ranInProcess(root: string, inputs: Parameters<typeof reviewRuleFindings>[1]): number {
    let computed = 0;
    reviewRulesAhead(root, inputs, () => {
      computed += 1;
      return [];
    });
    return computed;
  }

  it('is dropped when a source changed after it was read', () => {
    const { root, inputs, request } = reviewed({ [`${JAVA_ROOT}/shop/Rules.java`]: RULES });
    const folder = startedFolder(() => startReuseAhead(request));
    finished(folder);
    writeFileSync(path.join(root, JAVA_ROOT, 'shop/Rules.java'), RULES.replace('sum', 'total'));

    expect(ranInProcess(root, inputs)).toBe(1);
  });

  it('is left to Node when the structure engine is off', () => {
    vi.stubEnv('NITPICKER_STRUCTURE_ENGINE', 'off');
    const { request } = reviewed({ [`${JAVA_ROOT}/shop/Rules.java`]: RULES });
    const added = vi.spyOn(started, 'add');

    startReuseAhead(request);

    expect(added.mock.calls[0]?.[1].kind).toBeUndefined();
  });

  it.each([
    ['the engine', 'engine', ''],
    ['a Node process', undefined, 'off'],
  ])('keeps a run planned before Gradle in %s for a published module', (_name, kind, engine) => {
    vi.stubEnv(
      'NITPICKER_ENGINE',
      engine === 'off' ? engine : (process.env['NITPICKER_ENGINE'] ?? ''),
    );
    const { root, inputs, request } = reviewed({ [`${JAVA_ROOT}/shop/Rules.java`]: RULES });
    const added = vi.spyOn(started, 'add');
    const planned = startPlannedReview({ projectRoot: root, kotlin: false, policy: {} });
    const manifest = {
      sourceRoots: [JAVA_ROOT],
      testSourceRoots: ['src/test/java'],
      published: true,
    };
    const plan = [{ key: 'root', path: ':', dir: '', manifest }];
    writeFileSync(planned.planFile, JSON.stringify(plan));

    claimPlannedReview(planned.key, request);

    expect(added.mock.calls.map(([, run]) => run.kind)).toEqual([kind, kind]);
    expect(ranInProcess(root, inputs)).toBe(0);
  });
});

describe('the reuse step planned before Gradle', () => {
  it('runs in a Node process when the engine is off', () => {
    vi.stubEnv('NITPICKER_ENGINE', 'off');
    const added = vi.spyOn(started, 'add');

    planned(shop()).start();

    expect(added.mock.calls[0]?.[1].kind).toBeUndefined();
  });

  it('starts the launcher a caller passes instead of the engine', () => {
    const added = vi.spyOn(started, 'add');
    const inputs = { projectRoot: shop(), kotlin: false, policy: {} };

    startPlannedReuse({ key: 'planned:own', planFile: 'none' }, inputs, () => new ChildProcess());

    expect(added.mock.calls[0]?.[1].kind).toBeUndefined();
  });

  it('keeps a run that stopped at a plan it cannot read, and takes nothing from it', () => {
    const root = shop();
    const run = planned(root);
    const folder = startedFolder(run.start);
    writeFileSync(run.planFile, 'not a plan');
    finished(folder);
    const request = requestFor(root);

    claimPlannedReuse(run.key, request);

    expect(takeReuseAhead(request)).toBeUndefined();
  });
});
