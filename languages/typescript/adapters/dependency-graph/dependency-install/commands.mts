const INSTALL = 'install';
const FROZEN_LOCKFILE = '--frozen-lockfile';
const IGNORE_SCRIPTS = '--ignore-scripts';
const PREFER_OFFLINE = '--prefer-offline';

const COREPACK_HINT = 'npm install --global corepack && corepack enable';

const YARN_INSTALL_HINT = `Run \`${COREPACK_HINT} yarn\` or \`npm install --global yarn\`.`;

export type ManagerVersion = {
  name: string;
  major?: number;
};

export type ManagerAtRoot = ManagerVersion & {
  root: string;
};

type ManagerCommand = {
  binary: string;
  args: string[];
  ignoreYarnPath?: true;
  installHint: string;
};

const MANAGERS: Record<string, ManagerCommand> = {
  npm: {
    binary: 'npm',
    args: ['ci', IGNORE_SCRIPTS, '--no-audit', '--no-fund', PREFER_OFFLINE],
    installHint: 'Install Node.js, which includes npm.',
  },
  pnpm: {
    binary: 'pnpm',
    args: [INSTALL, FROZEN_LOCKFILE, IGNORE_SCRIPTS, '--ignore-pnpmfile', PREFER_OFFLINE],
    installHint: `Run \`${COREPACK_HINT} pnpm\` or \`npm install --global pnpm\`.`,
  },
  yarnClassic: {
    binary: 'yarn',
    args: [INSTALL, FROZEN_LOCKFILE, IGNORE_SCRIPTS, '--non-interactive', PREFER_OFFLINE],
    ignoreYarnPath: true,
    installHint: YARN_INSTALL_HINT,
  },
  yarnBerry2: {
    binary: 'yarn',
    args: [INSTALL, '--immutable', '--skip-builds'],
    ignoreYarnPath: true,
    installHint: YARN_INSTALL_HINT,
  },
  yarnBerry: {
    binary: 'yarn',
    args: [INSTALL, '--immutable', '--mode=skip-build'],
    ignoreYarnPath: true,
    installHint: YARN_INSTALL_HINT,
  },
  bun: {
    binary: 'bun',
    args: [INSTALL, FROZEN_LOCKFILE, IGNORE_SCRIPTS],
    installHint: 'Run `npm install --global bun` or see https://bun.sh/docs/installation.',
  },
};

function managerKey({ name, major }: ManagerVersion): string {
  if (name !== 'yarn') {
    return name;
  }
  if (major === 1) {
    return 'yarnClassic';
  }
  return major === 2 ? 'yarnBerry2' : 'yarnBerry';
}

export function isBerry({ name, major = 0 }: ManagerVersion): boolean {
  return name === 'yarn' && major > 1;
}

export function installInvocation(packageManager: ManagerVersion): {
  command: string;
  args: string[];
  installHint: string;
} {
  const manager = MANAGERS[managerKey(packageManager)];
  if (manager === undefined) {
    throw new Error(`Unknown package manager: ${packageManager.name}`);
  }
  const { binary, args, ignoreYarnPath = false, installHint } = manager;
  const environment = [
    'COREPACK_ENABLE_AUTO_PIN=0',
    ...(ignoreYarnPath ? ['YARN_IGNORE_PATH=1'] : []),
  ];
  return { command: 'env', args: [...environment, binary, ...args], installHint };
}
