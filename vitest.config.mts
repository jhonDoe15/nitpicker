import { durationFile } from './scripts/test-shards/duration-profile.mts';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { defineConfig } from 'vitest/config';
import type { TestSequencer, TestSpecification, Vitest } from 'vitest/node';
import {
  createDurationSequencer,
  readDurations,
  type DurationSequencer as Sequencer,
} from './scripts/test-shards/sequencer.mts';
import { testInclude } from './scripts/test-shards/selection/selection.mts';

const jvmEndToEnd =
  process.env['NITPICKER_JAVA_E2E'] === '1' || process.env['NITPICKER_KOTLIN_E2E'] === '1';

class DurationSequencer implements TestSequencer {
  readonly #sequencer: Sequencer;

  constructor(context: Vitest) {
    this.#sequencer = createDurationSequencer(context, readDurations(durationFile(process.env)));
  }

  shard(specifications: TestSpecification[]): TestSpecification[] {
    return this.#sequencer.shard(specifications);
  }

  sort(specifications: TestSpecification[]): TestSpecification[] {
    return this.#sequencer.sort(specifications);
  }
}

const { include, passWithNoTests } = testInclude(import.meta.dirname, process.env);

const MAVEN_RETRIES = path.join(import.meta.dirname, '.github', 'maven-retries.txt');
const mavenCentralRetries = readFileSync(MAVEN_RETRIES, 'utf8').trim().split(' ');

export default defineConfig({
  test: {
    environment: 'node',
    sequence: { sequencer: DurationSequencer },
    env: {
      NITPICKER_MAX_PARALLEL: '1',
      GITHUB_STEP_SUMMARY: '',
      NITPICKER_GITHUB_OUTPUT: 'off',
      NITPICKER_SHARED_BUILD_DIRECTORY: '',
      NITPICKER_PROJECT_LISTINGS: 'off',
      NITPICKER_RUN_MEMORY_MB: '',
      ...(jvmEndToEnd
        ? {
            MAVEN_OPTS: [process.env['MAVEN_OPTS'], ...mavenCentralRetries]
              .filter(Boolean)
              .join(' '),
          }
        : {}),
    },
    include: [...include],
    passWithNoTests,
    coverage: {
      provider: 'custom',
      customProviderModule: './scripts/test-coverage/coverage-provider.mts',
      include: ['{core,languages,shared,scripts}/**/*.{ts,mts,cts,js,mjs,cjs}'],
      exclude: ['**/*.test.*', '**/fixtures/**', '**/*.d.ts'],
    },
    testTimeout: 30_000,
    hookTimeout: 30_000,
    globalSetup: ['./scripts/reference/global-setup.mts', './scripts/test-engine/global-setup.mts'],
    setupFiles: jvmEndToEnd ? ['./scripts/test-shards/repository-timeouts.mts'] : [],
  },
});
