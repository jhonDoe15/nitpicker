import { describe, expect, it } from 'vitest';
import { createReuseProjects } from '../test-support/reuse-projects.mts';
import { readJvmReuse } from '../test-support/whole-reuse.mts';

const { project } = createReuseProjects();

function classOf(name: string, library: string, order = 'order'): string {
  return `package shop;

import ${library};

public class ${name} {
  void check(Order order, Prices prices, Shelf shelf) {
    Bill bill = prices.billFor(order.lines(), order.customer(), prices.today());
    shelf.reserve(order.lines(), bill.number());
    if (bill.total() > order.limit()) { bill.split(order.limit(), prices.today()); }
    shelf.release(${order}.lines().first());
  }
}
`;
}

function reported(root: string, library: string, other = library): string[] {
  const folder = `${root}/src/main/java`;
  const files = {
    [`${folder}/shop/First.java`]: classOf('First', library),
    [`${folder}/shop/Second.java`]: classOf('Second', other, 'shelf.next()'),
  };
  const projects = [{ path: root, sourceRoots: [folder], testRoots: [], dependencies: [] }];
  return readJvmReuse(project(files), { projects })
    .findings.filter(({ rule }) => rule === 'near-duplicate')
    .map(({ symbol }) => String(symbol));
}

describe('copies between test files that a project keeps among its main sources', () => {
  it.each([
    ['testsuite', 'org.junit.jupiter.api.Test'],
    ['test/it/parser', 'org.hamcrest.MatcherAssert'],
    ['shop-test-support', 'org.assertj.core.api.Assertions'],
    ['benchmarks', 'org.openjdk.jmh.annotations.Benchmark'],
    ['shop-core', 'org.openjdk.jmh.annotations.Benchmark'],
  ])('are left alone in %s with %s', (root, library) => {
    expect(reported(root, library)).toEqual([]);
  });

  it.each([
    ['a helper of a test module that uses no test library', 'shop-test', 'java.util.List'],
    ['a product that offers its own test rule', 'shop-core', 'org.junit.rules.TestRule'],
    ['a product whose name only holds the word', 'contest', 'org.junit.rules.TestRule'],
  ])('are reported in %s', (_, root, library) => {
    expect(reported(root, library)).toEqual(['Second.check(Order,Prices,Shelf)']);
  });

  it('are reported between a test file and a helper', () => {
    expect(reported('shop-test', 'org.junit.jupiter.api.Test', 'java.util.List')).toEqual([
      'Second.check(Order,Prices,Shelf)',
    ]);
  });
});
