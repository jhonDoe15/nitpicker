function run() { const stage = mkdtempSync(path.join(tmpdir(), 'stage-')); for (const entry of readdirSync(projectRoot)) {
  symlinkSync(path.join(projectRoot, entry), path.join(stage, entry)); } link(); spawn('tsc', [], { cwd: stage }); } function link() {
      const p = 'node_modules'; } run();