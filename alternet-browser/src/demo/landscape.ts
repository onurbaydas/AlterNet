/** Draws the pictures of the sample photo journal, so the demo needs no image files. */
export interface Scene {
  seed: number;
  sky: [string, string, string];
  hills: [string, string];
  sun?: { x: number; y: number; r: number; color: string };
  water?: boolean;
}

const W = 1200;
const H = 800;

export function landscape({ seed, sky, hills, sun, water }: Scene): string {
  let state = seed;
  const random = () => {
    state = (state * 1103515245 + 12345) % 2147483648;
    return state / 2147483648;
  };
  const horizon = water ? 520 : H;
  const layers = 6;
  const ridges = Array.from({ length: layers }, (_, layer) => {
    const depth = layer / (layers - 1);
    const base = 300 + depth * (horizon - 340);
    const waves = Array.from({ length: 5 }, (_, i) => ({
      f: ((i + 1) * (1.2 + random())) / W,
      p: random() * 7,
      a: ((26 + depth * 34) * (0.6 + random())) / (i + 1),
    }));
    let d = `M0 ${H}`;
    for (let x = 0; x <= W; x += 10) {
      const y = waves.reduce((sum, w) => sum + Math.sin(x * w.f * 6.28 + w.p) * w.a, base) + random() * 4 * depth;
      d += `L${x} ${y.toFixed(1)}`;
    }
    return `<path d="${d}L${W} ${H}z" fill="color-mix(in oklab, ${hills[1]} ${Math.round(depth * 100)}%, ${hills[0]})"/>`;
  });
  const id = `s${seed}`;
  const land = `<g clip-path="url(#${id}c)">${ridges.join("")}</g>`;
  const disc = sun ? `<circle cx="${sun.x}" cy="${sun.y}" r="${sun.r * 5}" fill="url(#${id}g)"/><circle cx="${sun.x}" cy="${sun.y}" r="${sun.r}" fill="${sun.color}"/>` : "";
  const glow = sun ? `<radialGradient id="${id}g"><stop stop-color="${sun.color}" stop-opacity=".55"/><stop offset="1" stop-color="${sun.color}" stop-opacity="0"/></radialGradient>` : "";
  const ripples = water
    ? Array.from({ length: 46 }, () => {
        const y = horizon + 8 + random() ** 1.4 * (H - horizon);
        const w = 40 + random() * 260;
        return `<rect x="${(random() * W).toFixed()}" y="${y.toFixed()}" width="${w.toFixed()}" height="${(1 + (y - horizon) / 90).toFixed(1)}" rx="2" fill="${sky[1]}" opacity=".28"/>`;
      }).join("")
    : "";
  const mirror = water
    ? `<rect y="${horizon}" width="${W}" height="${H - horizon}" fill="${sky[2]}"/><g transform="matrix(1 0 0 -.55 0 ${horizon * 1.55})" opacity=".5" clip-path="url(#${id}w)">${ridges.join("")}</g>${ripples}`
    : "";
  return `<svg viewBox="0 0 ${W} ${H}" role="img"><defs><linearGradient id="${id}s" x2="0" y2="1"><stop stop-color="${sky[0]}"/><stop offset=".45" stop-color="${sky[1]}"/><stop offset=".8" stop-color="${sky[2]}"/></linearGradient>${glow}<clipPath id="${id}c"><path d="M0 0h${W}v${horizon}H0z"/></clipPath><clipPath id="${id}w"><path d="M0 0h${W}v${horizon}H0z"/></clipPath><filter id="${id}n"><feTurbulence type="fractalNoise" baseFrequency=".9" numOctaves="2" seed="${seed}"/><feColorMatrix values="0 0 0 0 .5 0 0 0 0 .5 0 0 0 0 .5 0 0 0 .16 0"/></filter></defs><rect width="${W}" height="${H}" fill="url(#${id}s)"/>${disc}${land}${mirror}<rect width="${W}" height="${H}" filter="url(#${id}n)" style="mix-blend-mode:overlay"/></svg>`;
}
