function run() { const stage = mkdtempSync(path.join(tmpdir(), 'stage-')); for (const entry of readdirSync(projectRoot)) {
  symlinkSync(path.join(projectRoot, entry), path.join(stage, entry)); } spawn(tool, ['--tsconfig', path.join(stage, 'tsconfig.json')], {
      env: { NODE_PATH: modules } }); }