function run() { const stage = mkdtempSync(path.join(tmpdir(), 'stage-')); for (const entry of readdirSync(projectRoot)) {
  symlinkSync(path.join(projectRoot, entry), path.join(stage, entry)); } spawn('tsc', [], { cwd: stage }); } function caller() {
      process.env.NODE_PATH = modules; run(); } caller(); run();