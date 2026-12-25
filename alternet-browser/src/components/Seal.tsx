/**
 * A small pattern derived from a key. The same address always gets the same
 * seal, which makes it easier to notice that a familiar name points to
 * another key. It is an aid for the eye, not a proof.
 */
const HUES = [172, 205, 32, 348, 262, 96, 52, 12];

const QUARTERS = ["M0 0h8A8 8 0 0 1 0 8z", "M0 0h8v8A8 8 0 0 1 0 0z", "M8 0v8H0A8 8 0 0 1 8 0z", "M0 0a8 8 0 0 1 8 8H0z"];

function hash(text: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 0x01000193);
  h ^= h >>> 15;
  h = Math.imul(h, 0x2c1b3c6d);
  return (h ^ (h >>> 13)) >>> 0;
}

export function Seal({ address, size = 20 }: { address: string; size?: number }) {
  const bits = hash(address);
  const hue = HUES[bits & 7] ?? 172;
  const cells = [0, 1, 2, 3].map((i) => (bits >>> (3 + i * 3)) & 7);
  return (
    <svg className="seal" width={size} height={size} viewBox="0 0 20 20" aria-hidden="true" style={{ "--hue": hue }}>
      <rect className="seal-ground" width="20" height="20" rx="4.5" />
      {cells.map((cell, i) => (
        <g key={i} transform={`translate(${2 + (i % 2) * 8} ${2 + (i >> 1) * 8})`} className={i === ((bits >>> 16) & 3) ? "seal-b" : "seal-a"}>
          {cell < 6 ? <path d={QUARTERS[cell % 4]} /> : <circle cx="4" cy="4" r={cell === 6 ? 4 : 2.2} />}
        </g>
      ))}
    </svg>
  );
}
