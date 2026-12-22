module.exports = {
  rootDir: '..',
  testEnvironment: 'jsdom',
  transform: {
    '^.+\\.tsx?$': [
      'ts-jest',
      { tsconfig: { jsx: 'react-jsx', esModuleInterop: true, isolatedModules: true } },
    ],
  },
};
