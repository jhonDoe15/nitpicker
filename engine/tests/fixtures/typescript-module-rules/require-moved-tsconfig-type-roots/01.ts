const folder = mkdtempSync(path.join(tmpdir(), 'x-'));
     const config = { extends: configPath, compilerOptions: { noEmit: true, typeRoots: [] } };
     writeFileSync(path.join(folder, 'tsconfig.json'), JSON.stringify(config));