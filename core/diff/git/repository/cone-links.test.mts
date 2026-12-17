import { existsSync, symlinkSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { commit, useGitFixtures } from '../test-support/git-repository.mts';
import { commitOf } from './base-ref.mts';
import { runGit } from './command.mts';
import { addTemporaryWorktree, isSparseWorktree } from './worktree.mts';

const { createGitRepository } = useGitFixtures();

const ORDERS = 'services/orders';

/**
 * Commits links into a split repository and checks it out with the orders cone handed in
 * directly, as if the cone prediction had missed every link.
 */
function checkedOutWithLinks(links: Readonly<Record<string, string>>) {
  const repository = createGitRepository({
    'README.md': 'top\n',
    'services/orders/settings.gradle': "include 'api'\n",
    'services/orders/api/src/Order.java': 'class Order {}\n',
    'tools/lint/Rule.java': 'class Rule {}\n',
  });
  for (const [link, target] of Object.entries(links)) {
    symlinkSync(target, path.join(repository.root, link));
  }
  commit(repository.root, 'links');
  const worktree = addTemporaryWorktree(repository.root, {
    commitSha: commitOf(repository.root, 'HEAD') ?? '',
    directoryName: 'head',
    cone: [ORDERS],
  });
  const root = worktree.worktreeRoot;
  const seen = {
    sparse: isSparseWorktree(root),
    resolved: Object.keys(links).map((link) => existsSync(path.join(root, link))),
    status: runGit(root, ['status', '--porcelain']),
  };
  worktree.remove();
  return seen;
}

describe('the links of a sparse head checkout', () => {
  it('redoes the checkout in full when a link in the cone reaches a file the cone left out', () => {
    expect(checkedOutWithLinks({ 'services/orders/lint': '../../tools/lint' })).toEqual({
      sparse: false,
      resolved: [true],
      status: '',
    });
  });

  it('redoes the checkout in full for a link beside a parent folder that the cone cuts off', () => {
    expect(checkedOutWithLinks({ 'rule.java': 'tools/lint/Rule.java' })).toEqual({
      sparse: false,
      resolved: [true],
      status: '',
    });
  });

  it('redoes the checkout in full when a link in the cone leaves the checkout', () => {
    expect(checkedOutWithLinks({ 'services/orders/up': '../../..' }).sparse).toBe(false);
    expect(checkedOutWithLinks({ 'services/orders/opt': '/opt/shared' }).sparse).toBe(false);
  });

  it('keeps the cone for links that stay in it or that dangle in the commit as well', () => {
    expect(
      checkedOutWithLinks({
        'services/orders/api/order': 'src/Order.java',
        'services/orders/gone': 'api/src/Gone.java',
        'services/orders/tools': '../../tools/absent',
      }),
    ).toEqual({ sparse: true, resolved: [true, false, false], status: '' });
  });
});
