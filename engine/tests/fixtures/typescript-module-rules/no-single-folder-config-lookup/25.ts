function pick(d) { if (existsSync(path.join(d, 'tsconfig.json'))) { return 'a'; } return; }
const config = pick(x) ?? DEFAULT_CONFIG;