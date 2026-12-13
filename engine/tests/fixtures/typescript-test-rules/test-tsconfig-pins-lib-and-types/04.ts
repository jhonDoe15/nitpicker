it('reads the program of an in-memory project', async () => {
  const api = spawnAPI({
    '/tsconfig.json': JSON.stringify({ compilerOptions: { jsx: 'react' } }),
    '/src/main.ts': 'export const x = 1;',
  });
  writeFileSync(join(dir, 'lib.json'), JSON.stringify({ compilerOptions: { noLib: true } }));
  writeFileSync(join(dir, 'tsconfig.json'), JSON.stringify({ compilerOptions: {} }));
  writeFiles(dir, { 'tsconfig.json': JSON.stringify({ compilerOptions: { strict: true } }) });
  await api.close();
});
