async function stage() {
      const folder = await fs.promises.mkdtemp(path.join(os.tmpdir(), 'x-'));
      const file = path.join(folder, 'tsconfig.json');
      await fs.promises.writeFile(file, JSON.stringify({ extends: configPath }, null, 2));
    }