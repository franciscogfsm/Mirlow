/** Home window, matching `tauri.conf.json`. */
export const HOME_SIZE = { width: 440, height: 640 };
export const HOME_MIN = { width: 380, height: 540 };

/**
 * While mirroring, the window may shrink to the phone. The standing minimum
 * is wider than a portrait picture, and that extra width becomes black bars
 * down both sides.
 */
// 290: the title bar's controls (capture, mini window, window buttons) need it.
export const MIRROR_MIN = { width: 290, height: 320 };

/** Caption height while a picture is showing. The title bar uses this exact height. */
export const MIRROR_BAR = 34;

/** How the bar slides in and out; the picture moves aside on the same curve, in step. */
export const BAR_MOTION = { duration: 0.42, ease: [0.22, 1, 0.36, 1] as const };
