import type TypeScript from 'typescript';
import { ts } from '../../syntax/typed.mts';
import type { SiteNode } from '../../design-types.mts';

const REFUSING_MESSAGE = /not (?:yet )?(?:implemented|supported)|unsupported/iu;
const REFUSING_ERROR = 'NotImplementedError';

function isRefusingMessage(message: TypeScript.Expression | undefined): boolean {
  return (
    message !== undefined &&
    (ts.isStringLiteralLike(message) || ts.isTemplateExpression(message)) &&
    REFUSING_MESSAGE.test(message.getText())
  );
}

function thrownRefusal(thrown: TypeScript.Expression): boolean {
  if (!(ts.isNewExpression(thrown) && ts.isIdentifier(thrown.expression))) {
    return false;
  }
  if (thrown.expression.text === REFUSING_ERROR) {
    return true;
  }
  const [message] = thrown.arguments ?? [];
  return thrown.expression.text === 'Error' && isRefusingMessage(message);
}

function blockBody(node: SiteNode): TypeScript.Block | undefined {
  return ts.forEachChild(node, (child) => (ts.isBlock(child) ? child : undefined));
}

export function refuses(node: SiteNode): boolean {
  const body = blockBody(node);
  if (body === undefined || body.statements.length !== 1) {
    return false;
  }
  const [only] = body.statements;
  return only !== undefined && ts.isThrowStatement(only) && thrownRefusal(only.expression);
}
