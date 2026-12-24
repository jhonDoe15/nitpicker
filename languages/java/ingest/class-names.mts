export function outerClass(className: string): string {
  return String(className.split('$')[0]);
}

export function simpleName(className: string): string {
  return className.slice(className.lastIndexOf('.') + 1);
}

const ROOT_PACKAGE = '(root)';

export function qualifiedClass(qualifier: string, className: string): string {
  if (qualifier === '') {
    return className;
  }
  return `${qualifier}/${className.includes('.') ? className : `${ROOT_PACKAGE}.${className}`}`;
}

export function packageOf(className: string): string {
  const index = className.lastIndexOf('.');
  return index < 0 ? '' : className.slice(0, index);
}
