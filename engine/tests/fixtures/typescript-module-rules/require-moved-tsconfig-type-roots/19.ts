const folder = mkdtempSync(path.join(os.tmpdir(), 'x-'));
      const config = { extends: configPath, compilerOptions: { noEmit: true }, files };
      writeFileSync(path.join(folder, 'tsconfig.json'), JSON.stringify(config));