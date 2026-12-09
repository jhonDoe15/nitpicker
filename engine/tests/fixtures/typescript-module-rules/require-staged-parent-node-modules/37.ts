async function run() {
      const stage = await mkdtemp(path.join(tmpdir(), 'stage-'));
      const entries = await readdir(projectRoot);
      await Promise.all(entries.map((entry) => symlink(path.join(projectRoot, entry), path.join(stage, entry))));
      await writeFile(path.join(stage, 'package.json'), text);
      await execa('vitest', ['run'], { cwd: stage });
    }