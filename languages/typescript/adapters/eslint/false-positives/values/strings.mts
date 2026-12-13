import { typescriptApi } from '../../../typed/typescript-program.mts';
import { type Report, ancestorsOf } from '../report-nodes.mts';

const ts = typescriptApi();

const DOUBLE_BRACE = /\$\{\{[\s\S]*?\}\}/gu;
const PLACEHOLDER = /\$\{[^}]*\}/u;

export function isTemplateLanguageText(report: Report): boolean {
  const literal = [report.node, ...ancestorsOf(report.node)].find(
    (node) => ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node),
  );
  if (literal === undefined) {
    return false;
  }
  const text = literal.getText(report.sourceFile);
  return text.includes('${{') && !PLACEHOLDER.test(text.replaceAll(DOUBLE_BRACE, ''));
}
