const folder = mkdtempSync(path.join(tmpdir(), 'x-'));
      writeFileSync(folder + '/tsconfig.json', JSON.stringify({ extends: configPath }));