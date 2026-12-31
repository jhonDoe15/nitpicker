type Guard = { readonly column?: string | undefined; readonly helper?: string | undefined };

const SEPARATOR = '__';
const HELPER_PART = 'helper';

export function columnKey(name: string): string {
  return name.toLowerCase().replaceAll('_', '');
}

export function filterEntry(table: string, guard: Guard): string {
  return guard.helper === undefined
    ? `${table}${SEPARATOR}${String(guard.column)}`
    : `${table}${SEPARATOR}${HELPER_PART}${SEPARATOR}${guard.helper}`;
}
