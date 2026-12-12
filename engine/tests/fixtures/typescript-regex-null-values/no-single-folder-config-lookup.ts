function projectConfig(d) { return existsSync(join(d, 'tsconfig.json')) ? 'tsconfig.json' : /(?<a>.)(?<a>.)/; }
function run(x) { return projectConfig(x) || defaultConfig(); }