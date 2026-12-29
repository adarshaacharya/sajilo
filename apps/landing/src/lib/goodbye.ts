// The goodbye on the footer's tailgate, फेरि भेटौँला, as it is painted.
//
// Yatra One runs the ँ into the vowel sign beside it, so the letters are set
// without one and the ँ, on a space of its own, is placed clear of them.
export const PAINTED = ["फेरि भेटौ", "ला"] as const;
export const BINDU = "\u00a0ँ";

const letters = encodeURIComponent(PAINTED.join("") + BINDU);

/** Yatra One, cut down to these letters. */
export const LETTERING_HREF = `https://fonts.googleapis.com/css2?family=Yatra+One&text=${letters}&display=swap`;
