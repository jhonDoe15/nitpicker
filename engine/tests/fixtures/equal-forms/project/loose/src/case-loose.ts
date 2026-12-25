interface Row {
  id: string;
  open: boolean;
}

export const silentMissingIsNotVisible = (rows: Row[], id: string) => rows.filter((row) => row.open).some((row) => row.id === id);
