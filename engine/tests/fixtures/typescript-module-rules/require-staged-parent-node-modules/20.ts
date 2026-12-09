function run() { const stage = mkdtempSync(path.join(tmpdir(), 'stage-')); for (const entry of entries) {
      symlinkSync(path.join(projectRoot, entry), path.join(stage, entry)); }
      spawn('tsc', [], { cwd: stage }); }