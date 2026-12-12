const folder = mkdtempSync(path.join(tmpdir(), 'x-'));
     const config = { extends: configPath };
     config.compilerOptions = { typeRoots: roots };
     writeFileSync(path.join(folder, 'tsconfig.json'), JSON.stringify(config));