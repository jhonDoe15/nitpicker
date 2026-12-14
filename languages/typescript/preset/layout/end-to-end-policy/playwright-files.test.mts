import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { importsPlaywright, playwrightFiles } from './playwright-files.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-playwright-'));

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('files that import Playwright', () => {
  it.each([
    ['an import', "import { test as base } from '@playwright/test';"],
    ['a type import', 'import type { Page } from "@playwright/test";'],
    ['a require', "const { test } = require('@playwright/test');"],
  ])('counts %s', (_name, text) => {
    expect(importsPlaywright(text)).toBe(true);
  });

  it.each([
    ['another package', "import { test } from 'vitest';"],
    ['a mention in text', "const name = '@playwright/test';"],
    ['a subpath of another package', "import { test } from '@playwright/test-utils';"],
  ])('leaves out %s', (_name, text) => {
    expect(importsPlaywright(text)).toBe(false);
  });

  it('lists no files while no manifest lists Playwright', () => {
    mkdirSync(path.join(root, 'playwright/lib'), { recursive: true });
    writeFileSync(
      path.join(root, 'playwright/lib/fixtures.ts'),
      "import { test } from '@playwright/test';",
    );

    expect(playwrightFiles(root)).toStrictEqual([]);
  });

  it('lists the code files of a project that import Playwright', () => {
    writeFileSync(
      path.join(root, 'package.json'),
      JSON.stringify({ devDependencies: { '@playwright/test': '1.50.0' } }),
    );
    mkdirSync(path.join(root, 'playwright/lib'), { recursive: true });
    writeFileSync(
      path.join(root, 'playwright/lib/fixtures.ts'),
      "import { test } from '@playwright/test';",
    );
    writeFileSync(
      path.join(root, 'playwright/README.md'),
      "import { test } from '@playwright/test';",
    );
    writeFileSync(path.join(root, 'index.ts'), "import { test } from 'vitest';");

    expect(playwrightFiles(root)).toStrictEqual(['playwright/lib/fixtures.ts']);
    rmSync(path.join(root, 'package.json'));
  });
});
