import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import type { FileMap } from '../../../core/diff/git/test-support/fixture-files.mts';
import { fixtureGit, useGitFixtures } from '../../../core/diff/git/test-support/git-repository.mts';
import { trackedFiles } from '../tracked-files.mts';
import { LARGE_FILE_BYTES } from '../../project-rules/hygiene-rules.mts';
import { withoutExcepted } from '../rules.mts';
import { collectRepositoryFindings, REPOSITORY_HYGIENE_TOOL } from './repository-files.mts';
import type { PathFinding } from '../check-types.mts';

const { createGitRepository } = useGitFixtures();

const PRIVATE_KEY_HEADER = ['-----BEGIN', 'PRIVATE KEY-----'].join(' ');
const PRIVATE_KEY_FOOTER = ['-----END', 'PRIVATE KEY-----'].join(' ');
const KEY_BODY = 'MIIEvQIBADANBgkqhkiG9w0BAQEFAASC'.repeat(2);

function check(files: FileMap, change: (root: string) => void = () => undefined): PathFinding[] {
  const { root } = createGitRepository(files);
  change(root);
  return collectRepositoryFindings({ projectRoot: root, files: trackedFiles(root) });
}

const summary = (findings: readonly PathFinding[]) =>
  findings.map(({ rule, path: file }) => `${rule} ${file}`);

describe('committed env files', () => {
  it('flags a listed env file outside the project without reading it', () => {
    const { root } = createGitRepository({ 'src/a.ts': 'export {};\n' });
    const files = ['../outside/.env'];

    expect(summary(collectRepositoryFindings({ projectRoot: root, files }))).toEqual([
      'committed-env-file ../outside/.env',
    ]);
  });

  it('flags env files and their variants, but not templates or source files', () => {
    const findings = check({
      '.env': 'API_KEY=sk_live_1\n',
      '.env.production': 'DB_PASSWORD=hunter2\n',
      '.env.sample.prod': 'DB_PASSWORD=hunter2\n',
      '.env.example.local': 'DB_PASSWORD=hunter2\n',
      '.env-staging': 'DB_PASSWORD=hunter2\n',
      '.envrc': 'export TOKEN=1\n',
      'env.prod': 'DB_PASSWORD=hunter2\n',
      'config/prod.env': 'DB_PASSWORD=hunter2\n',
      '.env.example': 'API_KEY=\n',
      '.env.local.sample': 'A=\n',
      'example.env': 'A=\n',
      'src/.env.d.ts': 'export {};\n',
      'src/env.ts': 'export {};\n',
      'src/environment.ts': 'export {};\n',
    });

    expect(summary(findings)).toEqual([
      'committed-env-file .env',
      'committed-env-file .env-staging',
      'committed-env-file .env.example.local',
      'committed-env-file .env.production',
      'committed-env-file .env.sample.prod',
      'committed-env-file .envrc',
      'committed-env-file config/prod.env',
      'committed-env-file env.prod',
    ]);
    expect(findings[0]).toEqual({
      tool: REPOSITORY_HYGIENE_TOOL,
      rule: 'committed-env-file',
      path: '.env',
      identity: 'file:.env',
      message:
        'Environment file .env is committed and holds secret values. Remove it, rotate what it held, ' +
        'and commit a .env.example with placeholder values. If this is intended, add ' +
        '{"rule":"committed-env-file","paths":[".env"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
      classification: 'enforceable',
    });
  });

  it('leaves env files that hold only public build-time values', () => {
    const findings = check({
      '.env.development': '# shown in the browser\nVITE_API_URL=https://example.test\n\n',
      '.env.test': 'export NEXT_PUBLIC_SITE=demo\r\nPUBLIC_FLAG=1\n',
      '.env.empty': '# nothing yet\n',
      '.env.local':
        'VITE_API_URL=https://example.test\nDATABASE_URL=postgres://app:hunter2@db/app\n',
      '.env.multiline': 'VITE_A=1\n  continued\n',
    });

    expect(summary(findings)).toEqual([
      'committed-env-file .env.local',
      'committed-env-file .env.multiline',
    ]);
  });
});

describe('committed env files without secret values', () => {
  it('leaves references, placeholders and non-secret settings', () => {
    const findings = check({
      '.env.helm':
        'DB_PASSWORD=ref+vault://secret/data/app#password\nAWS_DEFAULT_REGION=eu-west-1\n',
      '.env.refs': `A_TOKEN=op://vault/item/field\nB_SECRET="\${B_SECRET}"\nC_KEY=ENC[AES256_GCM,data:abc]\n`,
      '.env.compose': 'COMPOSE_PROJECT_NAME=myapp\n',
      '.env.blank': 'API_KEY=\nDB_PASSWORD=changeme\nTOKEN=<token>\n',
      '.env.mixed':
        'DB_PASSWORD=ref+vault://x#y\nAWS_SECRET_ACCESS_KEY=hunter2\nSECRET_KEY=abc123\n',
      '.env.aws': 'REGION=us-east-1\nAWS_SECRET_ACCESS_KEY=wJalrXUtnFEMI\n',
      '.env.binary': 'A=1\0\n',
    });

    expect(summary(findings)).toEqual([
      'committed-env-file .env.aws',
      'committed-env-file .env.binary',
      'committed-env-file .env.mixed',
    ]);
  });
});

describe('committed env files with look-alike references and embedded secrets', () => {
  it('reports literal values that only start with a dollar sign or hide in URLs and short names', () => {
    const findings = check({
      '.env.dollar': 'PASSWORD=$ecret123!\n',
      '.env.redis': 'REDIS_URL=redis://:p4ssw0rd@h:6379\n',
      '.env.pass': 'DB_PASS=Zx9!kLm2\n',
      '.env.jwt': 'JWT=eyJhbGciOiJIUzI1NiJ9.e30.abc\n',
      '.env.refs': `PASSWORD=\${PASSWORD}\nDB_PASS=$DB_PASS\nREDIS_URL=redis://:\${PW}@h\n`,
      '.env.plain': 'COMPOSE_PROJECT_NAME=myapp\nPRIVATE_NETWORK=backend\n',
    });

    expect(summary(findings)).toEqual([
      'committed-env-file .env.dollar',
      'committed-env-file .env.jwt',
      'committed-env-file .env.pass',
      'committed-env-file .env.redis',
    ]);
  });
});

describe('committed private keys', () => {
  it('flags key blocks in any text file and key stores by name, but not trust stores', () => {
    const findings = check({
      'deploy/id_rsa': 'x\n',
      'ssl/server.p12': 'x\n',
      'ssl/server.pem': `${PRIVATE_KEY_HEADER}\n${KEY_BODY}\n${KEY_BODY.slice(0, 20)}==\n${PRIVATE_KEY_FOOTER}\n`,
      'ssl/ca.pem': '-----BEGIN CERTIFICATE-----\nabc\n',
      'src/fixture.json': `{"key": "${PRIVATE_KEY_HEADER}\\n${KEY_BODY}\\n${PRIVATE_KEY_FOOTER}"}\n`,
      'src/Keys.java': `String pem = "${PRIVATE_KEY_HEADER}\\n"\n    + "${KEY_BODY}\\n"\n    + "${PRIVATE_KEY_FOOTER}";\n`,
      'src/Armour.java': `pem.replace("${PRIVATE_KEY_HEADER}", "").replace("${PRIVATE_KEY_FOOTER}", "");\n`,
      'src/Upload.java': `String notAKey = "${PRIVATE_KEY_HEADER}\\nnot a key\\n${PRIVATE_KEY_FOOTER}";\n`,
      'src/Check.java': `if (pem.contains("${PRIVATE_KEY_HEADER}")) {\n  return parsePrivateKeyFromArmouredTextWithDefaultProvider(pem);\n}\n`,
      'src/Digest.java': `if (pem.startsWith("${PRIVATE_KEY_HEADER}")) {\n  String sha = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";\n  shouldRejectTheRequestWhenTheUserHasNoRoleAssigned();\n}\n`,
      'keys/secret.asc': `-----BEGIN PGP PRIVATE KEY BLOCK-----\n\n${KEY_BODY}\n-----END PGP PRIVATE KEY BLOCK-----\n`,
      'src/test/resources/truststore.jks': 'x\n',
      'jre/lib/security/cacerts': 'x\n',
      'ssh/id_rsa.pub': 'ssh-rsa AAAA\n',
    });

    expect(findings.map(({ message }) => message.split('. ')[0])).toEqual([
      'deploy/id_rsa may hold a private key',
      'keys/secret.asc holds a private key',
      'src/Keys.java holds a private key',
      'src/fixture.json holds a private key',
      'ssl/server.p12 may hold a private key',
      'ssl/server.pem holds a private key',
    ]);
  });

  it('passes over a key that git still finds in its index and the folder no longer has', () => {
    const key = `${PRIVATE_KEY_HEADER}\n${KEY_BODY}\n${PRIVATE_KEY_FOOTER}\n`;
    const findings = check({ 'config/server.txt': key }, (root) => {
      fixtureGit(root, ['update-index', '--assume-unchanged', 'config/server.txt']);
      rmSync(path.join(root, 'config/server.txt'));
    });

    expect(findings).toEqual([]);
  });

  it('leaves throwaway keys and key stores in test and fixture folders', () => {
    const key = `${PRIVATE_KEY_HEADER}\n${KEY_BODY}\n${PRIVATE_KEY_FOOTER}\n`;
    const findings = check({
      'src/test/resources/ssl/test-key.pem': key,
      'src/intTest/resources/keystore.jks': 'x\n',
      'module/src/dockerTest/resources/server.p12': 'x\n',
      'packages/auth/__fixtures__/id_rsa': key,
      'tests/keys/client.pem': key,
      'config/server.pem': key,
      'config/server.p12': 'x\n',
      'src/attestation/signing.pem': key,
    });

    expect(summary(findings)).toEqual([
      'committed-private-key config/server.p12',
      'committed-private-key config/server.pem',
      'committed-private-key src/attestation/signing.pem',
    ]);
  });
});

describe('binaries and large files', () => {
  it('flags archives and compiled binaries, but not the tooling projects commit on purpose', () => {
    const findings = check({
      'libs/tool.jar': 'x',
      'release/app.zip': 'x',
      'native/addon.node': 'x',
      'gradle/wrapper/gradle-wrapper.jar': 'x',
      '.mvn/wrapper/maven-wrapper.jar': 'x',
      '.yarn/releases/yarn-4.5.0.cjs': 'x',
      '.yarn/cache/lodash-npm-4.17.21.zip': 'x',
      '.yarn/plugins/plugin.cjs': 'x',
      'vendor/nitpicker-1.0.0.tgz': 'x',
      'vendor/other-1.0.0.tgz': 'x',
      'web/vendor/lib-2.0.0.tgz': 'x',
      'package.json': JSON.stringify({
        devDependencies: { nitpicker: 'file:vendor/nitpicker-1.0.0.tgz', zod: '^4.0.0' },
      }),
      'web/package.json': JSON.stringify({ dependencies: { lib: 'file:./vendor/lib-2.0.0.tgz' } }),
      'broken/package.json': '{',
    });

    expect(summary(findings)).toEqual([
      'committed-binary libs/tool.jar',
      'committed-binary native/addon.node',
      'committed-binary release/app.zip',
      'committed-binary vendor/other-1.0.0.tgz',
    ]);
  });

  it.each([
    ['a relative path (Yarn 1)', 'package.json', './vendor/nitpicker-1.0.0.tgz'],
    ['a parent path', 'web/package.json', '../vendor/nitpicker-1.0.0.tgz'],
    ['a bare relative archive', 'package.json', 'vendor/nitpicker-1.0.0.tgz'],
    ['a link: spec', 'package.json', 'link:vendor/nitpicker-1.0.0.tgz'],
    ['a portal: spec', 'package.json', 'portal:vendor/nitpicker-1.0.0.tgz'],
  ])('leaves a tarball a dependency points at with %s', (_name, manifest, spec) => {
    const findings = check({
      'vendor/nitpicker-1.0.0.tgz': 'x',
      'vendor/other-1.0.0.tgz': 'x',
      [manifest]: JSON.stringify({ devDependencies: { nitpicker: spec } }),
    });

    expect(summary(findings)).toEqual(['committed-binary vendor/other-1.0.0.tgz']);
  });

  it('leaves binary fixtures in test and fixture folders', () => {
    const findings = check({
      'src/test/resources/plugins/sample.jar': 'x',
      'packages/core/__fixtures__/sample.bin': 'x',
      'core/src/testFixtures/resources/archive.zip': 'x',
      'testdata/module.so': 'x',
      'libs/tool.jar': 'x',
      'src/main/resources/latest.zip': 'x',
      'src/latest/bundle.zip': 'x',
    });

    expect(summary(findings)).toEqual([
      'committed-binary libs/tool.jar',
      'committed-binary src/latest/bundle.zip',
      'committed-binary src/main/resources/latest.zip',
    ]);
  });

  it('does not exempt an archive that no dependency spec points at', () => {
    const findings = check({
      'vendor/a-1.0.0.tgz': 'x',
      'vendor/b-1.0.0.tgz': 'x',
      'vendor/c-1.0.0.tgz': 'x',
      'package.json': JSON.stringify({
        dependencies: {
          a: 'https://example.test/vendor/a-1.0.0.tgz',
          b: 'owner/vendor',
          c: '^1.0.0',
        },
        scripts: { pack: 'tar -xzf vendor/c-1.0.0.tgz' },
      }),
    });

    expect(summary(findings)).toEqual([
      'committed-binary vendor/a-1.0.0.tgz',
      'committed-binary vendor/b-1.0.0.tgz',
      'committed-binary vendor/c-1.0.0.tgz',
    ]);
  });

  it('flags a committed file over the size limit, but not lock files or tooling', () => {
    const oversize = 'a'.repeat(LARGE_FILE_BYTES + 1);
    const findings = check({
      'assets/hero.png': oversize,
      'assets/exact.png': 'a'.repeat(LARGE_FILE_BYTES),
      'package-lock.json': oversize,
      'npm-shrinkwrap.json': oversize,
      'gradle.lockfile': oversize,
      'data/report-lock.json': oversize,
      '.pnp.cjs': oversize,
    });

    expect(summary(findings)).toEqual([
      'large-file assets/hero.png',
      'large-file data/report-lock.json',
    ]);
    expect(findings[0]?.message.split('. ')[0]).toBe('assets/hero.png is 1.0 MB (limit 1 MB)');
  });

  it('has no size for a listed file that git does not store, so it is not large', () => {
    const { root } = createGitRepository({ 'a.txt': 'a\n' });

    expect(
      collectRepositoryFindings({ projectRoot: root, files: ['a.txt', 'unstored.bin2'] }),
    ).toEqual([]);
  });

  it('sizes what git stores, so a large-file storage pointer passes', () => {
    const findings = check(
      { 'design.psd': 'version https://git-lfs.github.com/spec/v1\n' },
      (root) => {
        writeFileSync(path.join(root, 'design.psd'), 'a'.repeat(LARGE_FILE_BYTES + 1));
      },
    );

    expect(findings).toEqual([]);
  });
});

describe('committed build output', () => {
  const manifest = (value: unknown) => JSON.stringify(value);
  const folders = (findings: readonly PathFinding[]) =>
    findings.map(({ rule, path: anchor, identity }) => `${rule} ${identity} at ${anchor}`);

  it('flags output folders next to a project manifest and framework caches anywhere, once each', () => {
    const findings = check({
      'package.json': manifest({ name: 'app', private: true }),
      'dist/index.js': 'x',
      'dist/assets/index-1a2b.js': 'x',
      'coverage/lcov.info': 'x',
      'packages/web/package.json': manifest({ name: 'web' }),
      'packages/web/build/index.html': 'x',
      'packages/web/build/static/js/main.3f2a9c1b.js': 'x',
      'apps/site/.next/cache/data': 'x',
      'docs/storybook-static/index.html': 'x',
      'services/api/pom.xml': '<project/>',
      'services/api/target/api.jar': 'x',
      'services/api/src/main/java/com/acme/build/Builder.java': 'x',
      'services/api/src/main/java/com/acme/out/Out.java': 'x',
      'tools/out/notes.md': 'x',
      'src/dist/index.ts': 'x',
    });

    expect(folders(findings)).toEqual([
      'committed-build-output apps/site/.next|build-output at package.json',
      'committed-build-output coverage|build-output at package.json',
      'committed-build-output dist|build-output at package.json',
      'committed-build-output docs/storybook-static|build-output at package.json',
      'committed-build-output packages/web/build|build-output at packages/web/package.json',
      'committed-build-output services/api/target|build-output at services/api/pom.xml',
    ]);
    expect(findings[2]).toEqual({
      tool: REPOSITORY_HYGIENE_TOOL,
      rule: 'committed-build-output',
      path: 'package.json',
      identity: 'dist|build-output',
      message:
        'dist/ looks like build output tracked in git. Untrack it with `git rm -r --cached dist`, add ' +
        '`dist/` to .gitignore, and let CI produce it; if it holds sources or build scripts, rename it. ' +
        'If this is intended, add {"rule":"committed-build-output","paths":["dist/**"],"reason":"..."} to ' +
        '"exceptions" in nitpicker.config.json.',
      classification: 'enforceable',
      exceptionPaths: ['dist', 'dist/'],
    });
  });

  it.each([['dist/**'], ['dist'], ['dist/'], ['**/dist/**']])(
    'lifts the folder finding with the exception path %s',
    (glob) => {
      const findings = check({ 'package.json': manifest({ name: 'app' }), 'dist/a.js': 'x' });

      expect(
        withoutExcepted(findings, [{ rule: 'committed-build-output', paths: [glob] }]),
      ).toEqual([]);
    },
  );

  it('anchors a folder with no manifest above it to the folder itself', () => {
    const findings = check({ 'site/.next/cache/data': 'x' });

    expect(folders(findings)).toEqual([
      'committed-build-output site/.next|build-output at site/.next/',
    ]);
  });

  it('leaves build, out, target and coverage folders that hold sources or that the manifest runs', () => {
    const findings = check({
      'package.json': manifest({
        name: 'app',
        scripts: { build: 'node build/build.js' },
        build: { directories: { buildResources: 'build' } },
      }),
      'build/build.js': 'x',
      'build/index.html': 'x',
      'build/icon.icns': 'x',
      'svc/pyproject.toml': '[project]\nname = "svc"\n',
      'svc/build/make_docs.py': 'x',
      'svc/coverage/__init__.py': 'x',
      'gradle/build.gradle.kts': 'plugins {}\n',
      'gradle/build/convention/Conventions.kt': 'x',
      'docs/package.json': manifest({ name: 'docs' }),
      'docs/build/guide.md': 'x',
      'docs/out/bundle.min.js': 'x',
      'docs/target/types.d.ts': 'x',
    });

    expect(folders(findings)).toEqual([
      'committed-build-output docs/out|build-output at docs/package.json',
      'committed-build-output docs/target|build-output at docs/package.json',
    ]);
  });

  it('leaves output that a GitHub Action or a package installed from git runs', () => {
    const findings = check({
      'action.yml':
        "name: act\nruns:\n  using: node20\n  main: 'dist/index.js'\n  post: dist/cleanup.js\n",
      'package.json': manifest({ name: 'act', private: true }),
      'dist/index.js': 'x',
      'lib/package.json': manifest({
        name: 'lib',
        exports: { '.': { import: './dist/index.mjs' } },
      }),
      'lib/dist/index.mjs': 'x',
      'built/package.json': manifest({
        name: 'built',
        main: 'dist/index.js',
        scripts: { prepare: 'tsc' },
      }),
      'built/dist/index.js': 'x',
      'web/package.json': manifest({ name: 'web', private: true, main: 'dist/main.js' }),
      'web/dist/main.js': 'x',
    });

    expect(folders(findings)).toEqual([
      'committed-build-output built/dist|build-output at built/package.json',
      'committed-build-output web/dist|build-output at web/package.json',
    ]);
  });
});

describe('a repository that git cannot search', () => {
  it('fails with what git said', () => {
    const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-no-repository-'));
    try {
      expect(() => collectRepositoryFindings({ projectRoot: folder, files: [] })).toThrow(
        /^git grep failed: fatal: /u,
      );
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });

  it('fails with why git could not be started', () => {
    vi.stubEnv('PATH', '');
    try {
      expect(() => collectRepositoryFindings({ projectRoot: tmpdir(), files: [] })).toThrow(
        new Error('git grep failed: spawnSync git ENOENT'),
      );
    } finally {
      vi.unstubAllEnvs();
    }
  });
});
