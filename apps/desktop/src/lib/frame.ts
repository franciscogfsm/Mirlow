/** Home window, matching `tauri.conf.json`. */
export const HOME_SIZE = { width: 440, height: 640 };
export const HOME_MIN = { width: 380, height: 540 };

/**
 * While mirroring, the window may shrink to the phone. The standing minimum
 * is wider than a portrait picture, and that extra width becomes black bars
 * down both sides.
 */
// 320: the title bar's controls (capture, rotate, mini window, window buttons) need it.
export const MIRROR_MIN = { width: 320, height: 320 };

/** Caption height while a picture is showing. The title bar uses this exact height. */
export const MIRROR_BAR = 34;

/** How the picture (and the rotate icon) turn: the window reshapes in about this time. */
export const TURN_SPRING = { type: "spring", stiffness: 170, damping: 24, mass: 0.9 } as const;

/** How the bar slides in and out; the picture moves aside on the same curve, in step. */
export const BAR_MOTION = { duration: 0.42, ease: [0.22, 1, 0.36, 1] as const };
