import { EyeOff, Lock, Pause } from "lucide-react";
import { AnimatePresence, animate, motion, useMotionValue } from "motion/react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { api, type Rect, type VideoSize } from "../lib/api";
import { BAR_MOTION, MIRROR_BAR, TURN_SPRING } from "../lib/frame";
import { useI18n } from "../lib/i18n";
import { pointerScale, useRemoteControl } from "../lib/useRemoteControl";

/** Space kept clear at the top of a full-screen stage while the controls show. */
const CONTROLS_HEIGHT = 56;
// The same as the corners Windows 11 gives the window, so the picture fills them with no dark wedges.
const WINDOWED_RADIUS = 8;
/**
 * How long a picture that comes back stays covered. The first frame shown on
 * waking can still be the one from before the pause; by now a fresh one has
 * replaced it.
 */
const RESUME_MS = 220;

/** The live picture stays hidden this long while its frame turns and the window reshapes. */
const TURN_MS = 560;
/** Below this size (either side) the paused picture says only what happened. */
const ROOMY = 220;
/**
 * The strip under a black picture that says why it is black. The web view
 * cannot draw over the picture, so the picture gives up this much height;
 * it is all black, so being squashed a little does not show.
 */
const DARK_STRIP = 44;

/** Why the picture has stopped, and what carries on without it. */
export interface PauseInfo {
  /** The device's screen went to sleep: it was locked. */
  locked: boolean;
  /** Its sound can still be heard. */
  sound: boolean;
  device: string | undefined;
}

interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** The largest box with the picture's proportions that fits inside `area`, centred. */
function fit(area: Box, aspect: number): Box {
  let width = area.width;
  let height = width / aspect;
  if (height > area.height) {
    height = area.height;
    width = height * aspect;
  }
  return {
    left: area.left + (area.width - width) / 2,
    top: area.top + (area.height - height) / 2,
    width,
    height,
  };
}

/**
 * What takes the picture's place while it is paused: a quiet, dark panel the
 * same shape as the screen, so a projector shows this and not the last frame.
 */
function PausedPanel({ pause, large, roomy }: { pause: PauseInfo; large: boolean; roomy: boolean }) {
  const { t, format } = useI18n();
  const { device, locked, sound } = pause;
  const headline = locked ? t.paused.locked : t.paused.stopped;
  const body = locked
    ? device
      ? format(t.paused.unlock, { device })
      : t.paused.unlockUnknown
    : device
      ? format(t.paused.waiting, { device })
      : t.paused.waitingUnknown;
  const Icon = locked ? Lock : Pause;

  return (
    <motion.div
      className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center px-5 text-center text-white"
      initial={{ opacity: 0, scale: 0.97 }}
      animate={{ opacity: 1, scale: 1, transition: { duration: 0.5, delay: 0.12, ease: [0.16, 1, 0.3, 1] } }}
      exit={{ opacity: 0, transition: { duration: 0.18 } }}
      role="status"
      aria-live="polite"
    >
      <span
        className={`flex shrink-0 items-center justify-center rounded-full border border-white/15 bg-white/[0.04] text-white/80 ${
          large ? "h-16 w-16" : "h-11 w-11"
        }`}
      >
        <Icon size={large ? 24 : 17} strokeWidth={1.8} />
      </span>
      <p className={`mt-4 font-semibold tracking-[-0.02em] ${large ? "text-[24px]" : "text-[16px]"}`}>
        {headline}
      </p>
      {roomy && (
        <p className={`mt-1.5 text-white/55 ${large ? "max-w-[420px] text-[15px]" : "max-w-[250px] text-[12.5px]"}`}>
          {body}
        </p>
      )}
      <AnimatePresence initial={false}>
        {sound && (
          <motion.p
            key="sound"
            className={`flex items-center gap-2 whitespace-nowrap font-medium text-white/75 ${large ? "mt-7 text-[14px]" : "mt-5 text-[12px]"}`}
            initial={{ opacity: 0, y: 4 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: 4 }}
            transition={{ duration: 0.3, ease: [0.16, 1, 0.3, 1] }}
          >
            <span className="sound-bars" aria-hidden="true">
              <i />
              <i />
              <i />
            </span>
            {t.paused.sound}
          </motion.p>
        )}
      </AnimatePresence>
    </motion.div>
  );
}

/**
 * Where the mirrored screen goes.
 *
 * The picture itself is drawn by a native window that the backend lays over
 * this component (see `video.rs`); the web view cannot draw it, and cannot
 * draw on top of it. So this component's job is to work out exactly which
 * rectangle the picture should occupy, keeping its proportions, and report it.
 * Everything outside that rectangle is ordinary interface.
 *
 * While the picture is paused (the phone was locked) the native window is
 * hidden, and the rectangle shows what happened instead.
 *
 * When the phone is paired as a Bluetooth mouse and keyboard (`control`),
 * clicking the picture hands the pointer and keys to the phone until Esc.
 */
export function MirrorStage({
  video,
  turn = 0,
  fullscreen,
  controlsVisible,
  hidden,
  pause,
  control,
  android,
  pointerSpeed,
  onCaptureChange,
  onToggleFullscreen,
}: {
  video: VideoSize;
  /** Quarter turns clockwise the picture is turned by (AirPlay only). */
  turn?: number;
  fullscreen: boolean;
  /** Full screen only: the controls are showing and need room. */
  controlsVisible: boolean;
  /** Something is open over the stage, so the picture must step aside. */
  hidden: boolean;
  /** Set while the picture has stopped. */
  pause: PauseInfo | null;
  /** A phone is connected over Bluetooth and can be worked from here. */
  control: boolean;
  /** The picture comes from an Android phone, whose pointer moves differently. */
  android: boolean;
  pointerSpeed: number;
  onCaptureChange: (captured: boolean) => void;
  onToggleFullscreen: () => void;
}) {
  // A turn hides the live picture, spins its empty frame from the old way
  // round to the new one as the window reshapes, then shows it turned.
  const rotate = useMotionValue(0);
  const lastTurn = useRef(turn);
  const [turning, setTurning] = useState(false);
  useEffect(() => {
    const step = (turn - lastTurn.current + 4) % 4;
    lastTurn.current = turn;
    if (step === 0) return;
    setTurning(true);
    rotate.set(step === 1 ? -90 : step === 3 ? 90 : 180);
    const spin = animate(rotate, 0, TURN_SPRING);
    const timer = window.setTimeout(() => setTurning(false), TURN_MS);
    return () => {
      spin.stop();
      window.clearTimeout(timer);
      rotate.set(0);
      setTurning(false);
    };
  }, [turn]);

  const containerRef = useRef<HTMLDivElement>(null);
  const pictureRef = useRef<HTMLDivElement>(null);
  const [area, setArea] = useState<Box | null>(null);
  const [settled, setSettled] = useState(false);
  const aspect = video.width / video.height;
  const paused = pause !== null;
  const { t } = useI18n();

  const [dark, setDark] = useState(false);
  useEffect(() => {
    const stop = api.onDark(setDark);
    return () => void stop.then((unlisten) => unlisten());
  }, []);

  // Covered at once when the picture pauses; uncovered a moment after it returns.
  const [uncovered, setUncovered] = useState(!paused);
  useEffect(() => {
    if (paused) {
      setUncovered(false);
      return;
    }
    const timer = window.setTimeout(() => setUncovered(true), RESUME_MS);
    return () => window.clearTimeout(timer);
  }, [paused]);

  useLayoutEffect(() => {
    const container = containerRef.current;
    if (!container) return;
    const measure = () => {
      const bounds = container.getBoundingClientRect();
      setArea({ left: bounds.left, top: bounds.top, width: bounds.width, height: bounds.height });
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(container);
    window.addEventListener("resize", measure);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", measure);
    };
  }, []);

  // Let the window finish resizing and the frame animate in before the
  // picture is laid over it.
  useEffect(() => {
    const timer = window.setTimeout(() => setSettled(true), 520);
    return () => window.clearTimeout(timer);
  }, []);

  // The bar cannot sit over the native picture, so the picture makes way
  // while it shows, gliding aside in step with it rather than jumping.
  const bar = fullscreen ? CONTROLS_HEIGHT : MIRROR_BAR;
  let whole = area && area.width > 0 && area.height > 0 ? fit(area, aspect) : null;
  // A window sized to the picture still lands a pixel or two off it once Windows
  // rounds it to whole pixels; filling it is invisible, a black hairline is not.
  if (area && whole && !fullscreen && area.width - whole.width <= 4 && area.height - whole.height <= 4) whole = area;
  const wanted = whole && controlsVisible && whole.top < bar ? bar : 0;
  const [inset, setInset] = useState(wanted);
  const insetRef = useRef(inset);
  useEffect(() => {
    const run = animate(insetRef.current, wanted, {
      ...BAR_MOTION,
      onUpdate: (value) => {
        insetRef.current = value;
        setInset(value);
      },
    });
    return () => run.stop();
  }, [wanted]);

  const picture: Box | null =
    area && whole
      ? inset > 0.5
        ? fit({ ...area, top: area.top + inset, height: area.height - inset }, aspect)
        : whole
      : null;

  const { captured, capture } = useRemoteControl(
    pictureRef,
    control && !hidden,
    pointerScale(pointerSpeed, video, picture?.width ?? 0, android),
    !android,
  );
  useEffect(() => onCaptureChange(captured), [captured]);

  const radius = fullscreen ? 0 : WINDOWED_RADIUS;
  const strip = dark && !paused && picture !== null && picture.height >= DARK_STRIP * 4 ? DARK_STRIP : 0;
  const visible = settled && !hidden && uncovered && !turning && picture !== null;
  const key = picture
    ? `${Math.round(picture.left)},${Math.round(picture.top)},${Math.round(picture.width)},${Math.round(picture.height)},${radius},${visible},${strip}`
    : "";

  useEffect(() => {
    if (!picture) return;
    const scale = window.devicePixelRatio || 1;
    const rect: Rect = {
      x: Math.round(picture.left * scale),
      y: Math.round(picture.top * scale),
      width: Math.round(picture.width * scale),
      height: Math.round((picture.height - strip) * scale),
    };
    void api.layoutVideo(rect, visible, Math.round(radius * scale));
    // `key` captures every value the native layout depends on.
  }, [key]);

  useEffect(
    () => () => {
      void api.layoutVideo({ x: 0, y: 0, width: 0, height: 0 }, false, 0);
    },
    [],
  );

  return (
    <div
      ref={containerRef}
      data-tauri-drag-region
      className="relative h-full w-full bg-black"
      onDoubleClick={onToggleFullscreen}
    >
      {picture && area && (
        <motion.div
          ref={pictureRef}
          // A picture that can be worked is not a handle to drag the window by.
          data-tauri-drag-region={control ? undefined : true}
          onClick={control ? capture : undefined}
          onDoubleClick={control ? (event) => event.stopPropagation() : undefined}
          className={`absolute overflow-hidden shadow-[0_18px_50px_-12px_rgba(0,0,0,0.55)] transition-colors duration-200 ${
            turning ? "bg-[#1c1c1e] ring-1 ring-white/10" : "bg-black"
          }`}
          style={{
            left: picture.left - area.left,
            top: picture.top - area.top,
            width: picture.width,
            height: picture.height,
            borderRadius: radius,
            rotate,
          }}
          initial={{ opacity: 0, scale: 0.94 }}
          animate={{ opacity: 1, scale: 1 }}
          transition={{ type: "spring", stiffness: 240, damping: 28 }}
        >
          <AnimatePresence>
            {strip > 0 && (
              <motion.p
                key="dark"
                className="pointer-events-none absolute inset-x-0 bottom-0 flex items-center justify-center gap-2 px-4 text-center text-[12px] leading-tight text-white/70"
                style={{ height: strip }}
                initial={{ opacity: 0, y: 6 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: 6 }}
                transition={{ duration: 0.35, ease: [0.16, 1, 0.3, 1] }}
                role="status"
                aria-live="polite"
              >
                <EyeOff size={14} strokeWidth={1.8} className="shrink-0" aria-hidden="true" />
                <span className="line-clamp-2">{t.paused.protected}</span>
              </motion.p>
            )}
            {pause && (
              <PausedPanel
                key="paused"
                pause={pause}
                large={fullscreen && picture.width >= 480 && picture.height >= 480}
                roomy={picture.width >= ROOMY && picture.height >= ROOMY}
              />
            )}
          </AnimatePresence>
        </motion.div>
      )}
    </div>
  );
}
