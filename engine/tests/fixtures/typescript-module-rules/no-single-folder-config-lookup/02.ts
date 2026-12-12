function pick(directory) { return existsSync(path.join(directory, 'tsconfig.json')) ? 'tsconfig.json' : undefined; }
const config = pick(x) ?? 'none';