export type GradleStatement = { readonly path: string[]; readonly text: string };
export type FileReader = (file: string) => string | undefined;
