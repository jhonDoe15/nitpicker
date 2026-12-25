export const T = ({ rows, users }: P) => rows.map((r) => show({ onClick: () => { const u = users.find((x) => x.id === r.userId); open(u); } }));
