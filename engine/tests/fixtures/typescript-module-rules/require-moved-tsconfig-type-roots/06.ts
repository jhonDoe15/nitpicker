const folder = mkdtempSync(path.join(tmpdir(), 'x-'));
     writeFileSync(path.join(folder, 'tsconfig.json'), text);