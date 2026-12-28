import { motion } from "motion/react";
import type { RpsHand } from "../../../types/api/RpsHand";

/** Whose arm it is: each has its own skin and sleeve, so the two are never
 * mixed up, on the table or in the row of past hands. */
export type RpsSide = "you" | "computer";

const LOOK = {
  you: { skin: "#e2a06e", crease: "#b06f42", sleeve: "#f3c64b" },
  computer: { skin: "#9a603f", crease: "#6d3f27", sleeve: "#c8213c" },
} as const;

/** The four fingers, index first: where each sits on the palm, how far it
 * reaches when open, and which way it leans in the hands that open it. */
const FINGERS = [
  { x: 41, reach: 62, paper: -15, scissors: -13 },
  { x: 61, reach: 74, paper: -5, scissors: 12 },
  { x: 81, reach: 66, paper: 5, scissors: null },
  { x: 101, reach: 48, paper: 17, scissors: null },
] as const;

/** Where the open fingers grow from, and how a folded one lies. */
const KNUCKLE = 126;
const FOLDED = { attrY: 88, height: 42, rotate: 0, strokeOpacity: 1 };

function finger({ reach, paper, scissors }: (typeof FINGERS)[number], hand: RpsHand) {
  const lean = hand === "paper" ? paper : hand === "scissors" ? scissors : null;
  if (lean === null) return FOLDED;
  // An open finger runs into the palm, so it has no outline of its own.
  return { attrY: KNUCKLE - reach - 26, height: reach + 26, rotate: lean, strokeOpacity: 0 };
}

const thumb = (hand: RpsHand) =>
  hand === "paper"
    ? { x: 46, y: 142, rotate: -52, strokeOpacity: 0 }
    : { x: 52, y: 146, rotate: 58, strokeOpacity: 1 };

/** The cuff's diamonds, after Dhaka cloth. */
const DIAMONDS = [39, 53, 67, 81, 95, 109];

/**
 * A hand reaching up from its sleeve, drawn from a palm, a thumb and four
 * fingers. Changing `hand` folds and unfolds the fingers rather than
 * swapping one picture for another; `seconds` is how long that takes.
 */
export function RpsHandDrawing({
  hand,
  side,
  seconds = 0,
  className,
}: {
  hand: RpsHand;
  side: RpsSide;
  seconds?: number;
  className?: string;
}) {
  const { skin, crease, sleeve } = LOOK[side];
  const transition = { duration: seconds, ease: "easeOut" as const };
  return (
    <svg viewBox="0 0 160 230" className={`rps-hand ${className ?? ""}`} aria-hidden="true">
      <path d="M40 200h80l10 110H30z" fill={sleeve} />
      <rect x="58" y="150" width="46" height="40" fill={skin} />
      <rect x="41" y="96" width="79" height="76" rx="26" fill={skin} />
      {FINGERS.map((each) => (
        <motion.rect
          key={each.x}
          width="19"
          rx="9.5"
          fill={skin}
          stroke={crease}
          strokeWidth="2.5"
          style={{ originX: 0.5, originY: 1 }}
          initial={false}
          animate={{ attrX: each.x, ...finger(each, hand) }}
          transition={transition}
        />
      ))}
      <motion.rect
        width="21"
        height="62"
        rx="10.5"
        fill={skin}
        stroke={crease}
        strokeWidth="2.5"
        // The joint, about which it swings across the palm.
        style={{ originX: 10 / 21, originY: 52 / 62 }}
        initial={false}
        animate={{ attrX: -10, attrY: -52, ...thumb(hand) }}
        transition={transition}
      />
      <rect x="34" y="182" width="94" height="30" rx="6" fill="#fff3d6" />
      {DIAMONDS.map((x, i) => (
        <path key={x} d={`M${x} 197l7-8 7 8-7 8z`} fill={i % 2 ? sleeve : "#1c1c22"} />
      ))}
    </svg>
  );
}
