type Named = { readonly file: string; readonly folder: string; readonly group: string };
type Bucket<Member> = readonly [key: string, members: readonly Member[]];
type FamilySize = {
  readonly modules: number;
  readonly maxModules: number;
  readonly parts: number;
  readonly codeParts: number;
};
type Parts = { readonly all: number; readonly code: number };
type Counted<Member> = {
  readonly bucket: Bucket<Member>;
  readonly folderOf: ReadonlyMap<string, string>;
  readonly parts: Parts;
};

function counted<Member extends Named>(bucket: Bucket<Member>): Counted<Member> {
  const [, members] = bucket;
  const partsOf = new Map<string, number>();
  for (const { file } of members) {
    partsOf.set(file, (partsOf.get(file) ?? 0) + 1);
  }
  const all = Math.max(...partsOf.values());
  return {
    bucket,
    folderOf: new Map(members.map(({ file, folder }) => [file, folder])),
    parts: { all, code: members[0]?.group === 'code' ? all : 0 },
  };
}

function partsByFile(buckets: readonly Counted<unknown>[]): Map<string, Parts> {
  const found = new Map<string, Parts>();
  for (const { folderOf, parts } of buckets) {
    for (const file of folderOf.keys()) {
      const known = found.get(file) ?? { all: 0, code: 0 };
      found.set(file, { all: known.all + parts.all, code: known.code + parts.code });
    }
  }
  return found;
}

function surviving<Member>(
  buckets: readonly Counted<Member>[],
  size: FamilySize,
): readonly Counted<Member>[] {
  const partsOf = partsByFile(buckets);
  function mayBelong(file: string): boolean {
    const parts = partsOf.get(file);
    return parts !== undefined && parts.all >= size.parts && parts.code >= size.codeParts;
  }
  const kept = buckets.filter(({ folderOf }) => {
    const folders = [...folderOf].filter(([file]) => mayBelong(file)).map(([, folder]) => folder);
    return new Set(folders).size >= size.modules;
  });
  return kept.length === buckets.length ? kept : surviving(kept, size);
}

/**
 * The buckets that a family can come from, told by names alone: every module of a family has a member in each bucket
 * the family shares, so a module whose buckets hold too few parts together belongs to none, and a bucket with too few
 * other modules yields none.
 */
export function familyBuckets<Member extends Named>(
  buckets: ReadonlyMap<string, readonly Member[]>,
  size: FamilySize,
): Bucket<Member>[] {
  const sized = [...buckets]
    .map((bucket) => counted(bucket))
    .filter(({ folderOf }) => folderOf.size >= size.modules && folderOf.size <= size.maxModules);
  return surviving(sized, size).map(({ bucket }) => bucket);
}
