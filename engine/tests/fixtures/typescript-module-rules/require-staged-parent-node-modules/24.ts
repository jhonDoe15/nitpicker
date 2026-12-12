const run = () => { const stage = mkdtempSync(path.join(tmpdir(), 'stage-')); for (const entry of readdirSync(projectRoot)) {
  symlinkSync(path.join(projectRoot, entry), path.join(stage, entry)); } spawn('tsc', [], { cwd: stage }); };
      run(); const hint = 'node_modules';