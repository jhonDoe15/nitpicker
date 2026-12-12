function projectConfig(d) { return existsSync(join(d, 'tsconfig.json')) ? 'tsconfig.json' : undefined; }
const config = projectConfig(x) ?? DEFAULT_CONFIG;