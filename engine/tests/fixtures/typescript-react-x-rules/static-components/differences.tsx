import { useMemo } from 'react';

const Anchor = () => <a />;
const Bold = () => <b />;

export function Link({ external }: { external: boolean }) {
  const Tag = useMemo(() => (external ? Anchor : Bold), [external]);
  const [Root, rootProps] = useSlot('root', Anchor);
  const Picked = useMemo(() => {
    if (external) {
      return Anchor;
    }
    return Bold;
  }, [external]);
  const Built = useMemo(() => withTheme(Anchor), []);
  const Themed = withTheme(Bold);
  return (
    <Root {...rootProps}>
      <Tag />
      <Picked />
      <Built />
      <Themed />
    </Root>
  );
}
