export async function access(slugs: string[], policyOf: PolicyOf) {
  const results: Results = { collections: {} };
  await Promise.all(
    slugs.map(async (slug) => {
      const policy = await policyOf(slug);
      results.collections = { ...results.collections, [slug]: policy };
    }),
  );
  return results;
}
