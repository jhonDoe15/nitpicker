function other() { const x = 'node_modules'; } function run() { const stage = mkdtempSync(path.join(tmpdir(), 'stage-')); for (const entry of readdirSync(projectRoot)) {
  symlinkSync(path.join(projectRoot, entry), path.join(stage, entry)); } spawn('node', [], {
        cwd: stage }); }