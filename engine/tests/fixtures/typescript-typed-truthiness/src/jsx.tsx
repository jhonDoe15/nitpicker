export function List({ count, label }: { readonly count: number; readonly label?: string }) {
  return count ? label : undefined;
}
