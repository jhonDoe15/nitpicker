const folder = mkdtempSync(path.join(tmpdir(), 'x-'));
     writeFileSync(path.join(folder, 'data.json'), JSON.stringify({ name: 'a' }));