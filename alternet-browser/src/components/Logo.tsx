/** The mark. The shapes are the same as in docs/brand/logo.svg. */
export function Logo({ size = 24 }: { size?: number }) {
  return (
    <svg className="icon" width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
      <path fill="#5fc4b9" d="M36.5 8H25l19 48h11.5z" />
      <path fill="#118278" d="M27.5 8H39L20 56H8.5z" />
      <circle fill="#e39a2d" cx="32" cy="50" r="6" />
    </svg>
  );
}
