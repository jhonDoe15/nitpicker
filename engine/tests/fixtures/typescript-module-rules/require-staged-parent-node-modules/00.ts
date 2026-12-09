function run() { const stage = mkdtempSync(path.join(tmpdir(), 'stage-')); for (const entry of readdirSync(projectRoot)) {
  symlinkSync(path.join(projectRoot, entry), path.join(stage, entry)); } symlinkSync(path.join(parent, 'node_modules'), path.join(stage, 'node_modules'));
      writeFileSync(path.join(stage, 'tsconfig.json'), text); }