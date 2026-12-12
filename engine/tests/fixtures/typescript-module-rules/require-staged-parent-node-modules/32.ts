function run() { const stage = mkdtempSync(path.join(tmpdir(), 'stage-')); const link = path.join(stage, 'x');
      for (const entry of readdirSync(projectRoot)) {
        symlinkSync(path.join(projectRoot, entry), path.join(link, link)); }
      spawn('tsc', [], { cwd: stage }); }