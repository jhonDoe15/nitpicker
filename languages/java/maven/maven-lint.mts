export { javaFiles } from './lint/java-files.mts';
export { runSpotbugs } from './security/spotbugs-run.mts';
export { runCheckstyle, writeCheckstyleSetup } from './lint/maven-checkstyle.mts';
export { runPmd, pmdFamilies, type PmdFamilies } from './pmd/maven-pmd-families.mts';

export const JAVAC_EXPORTS = ['api', 'file', 'parser', 'tree', 'util', 'code'].map(
  (name) => `--add-exports=jdk.compiler/com.sun.tools.javac.${name}=ALL-UNNAMED`,
);
