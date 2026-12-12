writeFileSync(path.join(tmpdir(), 'tsconfig.json'), JSON.stringify({ 'extends': a, compilerOptions: {
        skipLibCheck: true } }));