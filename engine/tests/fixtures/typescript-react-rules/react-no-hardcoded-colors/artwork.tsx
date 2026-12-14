export function EmptyState() {
  return (
    <svg viewBox="0 0 10 10" aria-hidden fill="#123456">
      <path d="M0 0h10v10H0z" fill="#f4a261" stroke="#000000" />
      <linearGradient>
        <stop offset="0" stopColor="#264653" />
      </linearGradient>
      <Shape fill="#abcdef" />
    </svg>
  );
}

export const Meta = () => <meta name="msapplication-TileColor" content="#da532c" />;
export const Box = () => <div style={{ color: '#ff0000' }} />;
export const Mark = () => <Icon color="#ff0000" fill="#00ff00" />;
