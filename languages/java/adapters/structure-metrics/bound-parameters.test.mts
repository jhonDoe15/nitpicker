import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { fieldsOf, listOf, parseJson } from '../../../../shared/values/readers.mts';
import { compiledMetrics, runMetrics } from './test-support/compiled-metrics.mts';

type Entry = Readonly<Record<string, unknown>>;

const SOURCE_ROOT = 'src/main/java';

const HANDLERS = `package demo;

import org.springframework.graphql.data.method.annotation.*;
import org.springframework.web.bind.annotation.RequestParam;

public class Handlers {
  @QueryMapping
  public Mono<Result> orders(@Argument("vendorRef") Long vendorRef, @Argument("since") LocalDate since,
                             @Argument("shade") Shade shade, @Argument("maxRows") Integer maxRows) {
    return null;
  }

  @GetMapping("/rows/{id}")
  public Result qualified(@org.springframework.web.bind.annotation.PathVariable("id") long id,
                          @RequestParam("q") String query) {
    return null;
  }

  @QueryMapping
  public Result mixed(@Argument("vendorRef") Long vendorRef, OrderService orders) {
    return null;
  }

  public void plain(int a, int b, int c, int d) {}
}
`;

const LOOKALIKES = `package demo;

import com.example.Argument;

public class Lookalikes {
  @interface QueryParam {}
  @interface ContextValue {}

  public void own(@Argument String a, @QueryParam String b) {}

  public void foreign(@com.example.Argument String a) {}

  public void bare(@ContextValue String a) {}
}
`;

const METRICS_CLASSES = compiledMetrics();
let root: string;
let entries: readonly Entry[];

function named(name: string): Entry {
  const entry = entries.find((candidate) => candidate['name'] === name);
  if (entry === undefined) {
    throw new Error(`no entry named ${name}`);
  }
  return entry;
}

beforeAll(() => {
  root = mkdtempSync(path.join(tmpdir(), 'nitpicker-bound-parameters-'));
  const sources = path.join(root, SOURCE_ROOT, 'demo');
  mkdirSync(sources, { recursive: true });
  writeFileSync(path.join(sources, 'Handlers.java'), HANDLERS);
  writeFileSync(path.join(sources, 'Lookalikes.java'), LOOKALIKES);
  const result = runMetrics(METRICS_CLASSES, {
    cwd: root,
    args: [path.join(root, 'structure.json'), path.join(root, 'classes.json'), root, SOURCE_ROOT],
  });
  if (result.status !== 0) {
    throw new Error(result.stderr);
  }
  entries = listOf(parseJson(readFileSync(path.join(root, 'structure.json'), 'utf8'))).map(
    fieldsOf,
  );
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('boundParameters in the JVM structure fallback', () => {
  it('flags a method whose parameters all carry a framework binding, simple or qualified', () => {
    expect(named('Handlers.orders')['boundParameters']).toBe(true);
    expect(named('Handlers.qualified')['boundParameters']).toBe(true);
  });

  it('does not flag a method with an unannotated parameter or with no annotated parameters', () => {
    expect(named('Handlers.mixed')).not.toHaveProperty('boundParameters');
    expect(named('Handlers.plain')).not.toHaveProperty('boundParameters');
  });

  it('does not flag same-named annotations the file does not import from a framework package', () => {
    expect(named('Lookalikes.own')).not.toHaveProperty('boundParameters');
    expect(named('Lookalikes.foreign')).not.toHaveProperty('boundParameters');
    expect(named('Lookalikes.bare')).not.toHaveProperty('boundParameters');
  });
});
