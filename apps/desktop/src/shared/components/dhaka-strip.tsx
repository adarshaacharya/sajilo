const TILE = 32;
const ROWS = 17;
const MIDDLE = 8;

/** Which thread shows at a crossing: 1 red, 2 marigold, 3 green, 0 the ground. */
function thread(x: number, y: number): 0 | 1 | 2 | 3 {
  if (y === 0 || y === ROWS - 1) return 1;
  if (y === 1 || y === ROWS - 2) return x % 4 < 2 ? 1 : 0;
  const down = Math.abs(y - MIDDLE);
  const large = Math.abs(x - TILE / 2) + down * 2;
  if (large <= 1) return 2;
  if (large <= 4) return 1;
  if (large <= 6) return 0;
  if (large <= 9) return 2;
  if (large <= 13) return 1;
  const small = Math.min(x, TILE - x) + down * 2;
  if (small <= 0) return 2;
  if (small <= 4) return 3;
  return 0;
}

const threads = ["", "", "", ""];
for (let y = 0; y < ROWS; y++) {
  for (let x = 0; x < TILE; x++) threads[thread(x, y)] += `M${x} ${y}h1v1h-1z`;
}

/** A band of Dhaka, the cloth of the topi: the weave on the website, small. */
export function DhakaStrip() {
  return (
    <svg className="dhaka-strip" aria-hidden="true" shapeRendering="crispEdges">
      <defs>
        <pattern
          id="dhaka-strip"
          width={TILE}
          height={ROWS}
          patternUnits="userSpaceOnUse"
          patternTransform="scale(0.6)"
        >
          <path fill="#b3392f" d={threads[1]} />
          <path fill="#d4a84a" d={threads[2]} />
          <path fill="#3c7a58" d={threads[3]} />
        </pattern>
      </defs>
      <rect width="100%" height="100%" fill="url(#dhaka-strip)" />
    </svg>
  );
}
