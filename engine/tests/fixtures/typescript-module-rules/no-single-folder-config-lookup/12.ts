function projectConfig(d) { return existsSync(join(d, 'tsconfig.json')) ? 'tsconfig.json' : null; }
function run(x) { return projectConfig(x) || defaultConfig(); }