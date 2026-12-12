function run() { const stage = mkdtempSync(path.join(tmpdir(), 'stage-')); for (const entry of readdirSync(projectRoot)) {
      symlinkSync(path.join(projectRoot, entry), flag ? path.join(stage, entry) : other); }
      spawn('tsc', [], { cwd: stage }); }