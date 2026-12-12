import i18next from 'i18next';
import { Trans } from 'react-i18next';

export function Notice({ user }: { user: string }) {
  return (
    <div>
      <Trans i18nKey="notice" values={{ user }} />
      <Trans i18nKey="count" values={{ count: 3 }} />
      <Trans i18nKey="unescaped" values={{ user }} shouldUnescape />
      <Trans i18nKey="options" values={{ user }} tOptions={{ lng: 'en' }} />
      <span>{i18next.t('direct', { user })}</span>
    </div>
  );
}
