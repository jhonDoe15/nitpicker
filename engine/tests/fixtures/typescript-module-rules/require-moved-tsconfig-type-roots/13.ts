const folder = mkdtempSync(path.join(tmpdir(), 'x-'));
     const config = { extends: configPath };
     Object.assign(config, extra);
     writeFileSync(path.join(folder, 'tsconfig.json'), JSON.stringify(config));