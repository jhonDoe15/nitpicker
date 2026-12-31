import { describe, expect, it } from 'vitest';
import { detectorFor } from '../test-support/detect-files.mts';
import { ROUTE_AUTH_CONVENTION, routeAuthEntries } from './route-auth.mts';
import { evidenceIn } from '../test-support/evidence-in.mts';

const detect = detectorFor(ROUTE_AUTH_CONVENTION);

const nest = (decorators: string, n: number): string =>
  `import { Controller, Get } from '@nestjs/common';\n@Controller('c${String(n)}')\nclass C${String(n)} { @Get() ${decorators} list() {} }\n`;
const express = (middleware: string, n: number): string =>
  `import express from 'express';\nconst app = express();\napp.get('/r${String(n)}', ${middleware}(req, res) => {});\n`;

function batch(
  prefix: string,
  count: number,
  make: (index: number) => string,
): Record<string, string> {
  return Object.fromEntries(
    Array.from({ length: count }, (_, index) => [`src/${prefix}${String(index)}.ts`, make(index)]),
  );
}

function nestProject(
  guarded: number,
  other: number,
  decorators = '@Authenticated({ permission: P.X })',
) {
  return {
    ...batch('g', guarded, (index) => nest(decorators, index)),
    ...batch('o', other, (index) => nest('@Authenticated()', 100 + index)),
  };
}

describe('typescript.routeAuth', () => {
  it('follows the decorator shape that 90% of the handlers declare', () => {
    expect(detect(nestProject(19, 1)).choice).toEqual(['nest__Authenticated__permission']);
  });

  it('counts a public marker as declared but never as the shape', () => {
    const files = {
      ...nestProject(15, 0),
      ...batch('p', 3, (index) => nest('@Public()', 200 + index)),
    };

    expect(detect(files).choice).toEqual(['nest__Authenticated__permission']);
    expect(detect(nestProject(2, 0)).choice).toEqual([]);
  });

  it('falls back to the missing guard when guards exist but no shape has a majority', () => {
    const files = {
      ...batch('a', 7, (index) => nest('@UseGuards(JwtGuard)', index)),
      ...batch('b', 5, (index) => nest('', 50 + index)),
    };

    expect(detect(files).choice).toEqual(['nest__fallback']);
  });

  it('stays silent when only a few handlers carry a guard', () => {
    const files = {
      ...batch('a', 2, (index) => nest('@UseGuards(JwtGuard)', index)),
      ...batch('b', 8, (index) => nest('', 50 + index)),
    };

    expect(detect(files).choice).toEqual([]);
  });

  it('ignores throttling and documentation decorators', () => {
    const files = {
      ...batch('a', 8, (index) => nest('@UseGuards(ThrottlerGuard) @ApiBearerAuth()', index)),
      ...batch('b', 2, (index) => nest('', 50 + index)),
    };

    expect(detect(files).choice).toEqual([]);
  });

  it('treats an auth middleware applied to all routes as a global guard', () => {
    const files = nestProject(19, 1);
    files['src/app.module.ts'] =
      'class M { configure(consumer) { consumer.apply(AuthMiddleware).forRoutes("*"); } }\n';

    expect(detect(files).choice).toEqual([]);
  });

  it('stays silent when a global guard exists or no route declares auth', () => {
    const files = {
      ...batch('b', 8, (index) => nest('@UseGuards(G)', index)),
      ...batch('c', 8, (index) => nest('', 50 + index)),
      'src/app.module.ts':
        'import { APP_GUARD } from "@nestjs/core";\nexport const x = APP_GUARD;\n',
    };
    const none = batch('n', 12, (index) => nest('', index));

    expect(detect(files).choice).toEqual([]);
    expect(detect(none).choice).toEqual([]);
  });

  it('follows the auth middleware that 90% of the Express routes use', () => {
    const files = {
      ...batch('r', 19, (index) => express('requireAuth, ', index)),
      'src/health.ts': express('', 99),
    };

    expect(detect(files).choice).toEqual(['route__requireAuth']);
  });

  it('reads the followed entries for the rule options', () => {
    expect(routeAuthEntries({ 'typescript.routeAuth': ['nest__fallback'] })).toEqual([
      'nest__fallback',
    ]);
    expect(routeAuthEntries({})).toEqual([]);
  });
});

describe('the route auth evidence of a file', () => {
  it.each([
    ['without a route', 'export const a = 1;\n'],
    ['that cannot be parsed', '@Controller( class'],
  ])('is empty for text %s', (_name, text) => {
    expect(evidenceIn('route-auth', text, 'a.ts')).toEqual([]);
  });

  it('counts the handlers, their shapes and the public ones', () => {
    const text = [
      "import { Controller, Get, UseGuards } from '@nestjs/common';",
      "@Controller('a')",
      'class A { @Get() @UseGuards(G) one() {}',
      "  @Get('b') @Public() @UseGuards(G) two() {}",
      "  @Get('c') three() {} }",
    ].join('\n');

    expect(evidenceIn('route-auth', text, 'a.ts')).toEqual([
      'h:nest#1',
      'a:nest#1',
      's:nest:UseGuards#1',
      'h:nest#2',
      'a:nest#2',
      'p:nest#2',
      's:nest:UseGuards#2',
      'sp:nest:UseGuards#2',
      'h:nest#3',
    ]);
  });

  it('marks a global guard', () => {
    const text =
      "import { APP_GUARD } from '@nestjs/core';\nexport const p = { provide: APP_GUARD };\n";

    expect(evidenceIn('route-auth', text, 'a.ts')).toEqual(['g:nest']);
  });
});

describe('the route auth convention', () => {
  it('names the most used shape, and ignores keys of no total', () => {
    const counts = {
      'h:route#1': 10,
      'x:route#1': 1,
      's:route#1': 1,
      's:route:a#1': 1,
      's:route:requireUser#1': 9,
      'p:route#1': 0,
      'sp:route:requireUser#1': 0,
    };

    expect(ROUTE_AUTH_CONVENTION.choose(counts)).toEqual(['route__requireUser']);
  });
});
