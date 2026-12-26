import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';

/** A constant that production code owns, for the case of a test that copies its value. */
export const OWNED_CONSTANT = { name: 'REPORT_FILE', value: 'reports/daily/summary.json' };

/** The project the fixtures are linted in. */
export const FIXTURE_ROOT = scratchTrees('nitpicker-lint-fixtures-')({
  'package.json': JSON.stringify({
    name: 'fixtures',
    type: 'module',
    devDependencies: { vitest: '4.1.12' },
  }),
  'tsconfig.json': JSON.stringify({
    compilerOptions: { strict: true, noEmit: true, module: 'esnext', target: 'es2023', types: [] },
    include: ['src'],
  }),
  'src/report-file.ts': `export const ${OWNED_CONSTANT.name} = '${OWNED_CONSTANT.value}';\n`,
});
