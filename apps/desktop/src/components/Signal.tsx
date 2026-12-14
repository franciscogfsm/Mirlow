import { LiquidGlass, Mark } from "@mirlow/ui";
import { motion } from "motion/react";

export type SignalMode = "idle" | "ready" | "active";

const RINGS = [1, 0.78, 0.56];

/**
 * The centrepiece of the waiting screen: a glass disc sending rings outward.
 * Still while starting, a slow pulse when ready, quicker once a device is
 * connecting. The rings pass behind the disc, so its rim visibly bends them.
 */
export function Signal({ mode, opening = false }: { mode: SignalMode; opening?: boolean }) {
  const pulses = mode === "idle" ? 0 : 3;
  const period = mode === "active" ? 1.8 : 3.6;
  // As Mirlow opens, the rings settle in from the disc outwards.
  const settle = (index: number) => (opening ? 0.22 + (RINGS.length - 1 - index) * 0.09 : 0);

  return (
    <div className="relative h-[232px] w-[232px] shrink-0" aria-hidden="true">
      {RINGS.map((scale, index) => (
        <motion.div
          key={scale}
          className="signal-ring"
          initial={opening ? { scale: scale * 0.62, opacity: 0 } : false}
          animate={{ scale, opacity: mode === "idle" ? 0.45 : 1 }}
          transition={{
            scale: { type: "spring", stiffness: 120, damping: 20, delay: settle(index) },
            opacity: { duration: 0.7, delay: settle(index) },
          }}
        />
      ))}
      {/* One wave goes out as the disc lands, then the steady pulse takes over. */}
      {opening && (
        <motion.div
          className="signal-ring"
          style={{ borderColor: "var(--accent)", borderWidth: 1.5 }}
          initial={{ scale: 0.42, opacity: 0 }}
          animate={{ scale: [0.42, 1.12], opacity: [0, 0.6, 0] }}
          transition={{ duration: 1.3, ease: [0.16, 1, 0.3, 1], delay: 0.28, times: [0, 0.22, 1] }}
        />
      )}
      <motion.div
        className="absolute inset-0"
        initial={opening ? { opacity: 0 } : false}
        animate={{ opacity: 1 }}
        transition={{ duration: 0.9, delay: opening ? 1.1 : 0 }}
      >
        {Array.from({ length: pulses }, (_, index) => (
          <div
            key={`${mode}-${index}`}
            className="signal-pulse"
            style={{
              animationDuration: `${period}s`,
              animationDelay: `${(index * period) / pulses}s`,
              borderColor: mode === "active" ? "var(--mint)" : undefined,
            }}
          />
        ))}
      </motion.div>

      <motion.div
        className="absolute left-1/2 top-1/2"
        style={{ x: "-50%", y: "-50%" }}
        animate={mode === "idle" ? { scale: [1, 0.96, 1] } : { scale: 1 }}
        transition={
          mode === "idle"
            ? { duration: 2.4, repeat: Infinity, ease: "easeInOut" }
            : { type: "spring", stiffness: 260, damping: 22 }
        }
      >
        {/* The disc lands first, with a little give. */}
        <motion.div
          initial={opening ? { scale: 0.55, opacity: 0 } : false}
          animate={{ scale: 1, opacity: 1 }}
          transition={{
            scale: { type: "spring", stiffness: 210, damping: 17, mass: 0.9, delay: 0.08 },
            opacity: { duration: 0.35, delay: 0.08 },
          }}
        >
          <LiquidGlass
            radius={999}
            bezel={26}
            depth={26}
            frost={0.5}
            style={{ width: 104, height: 104 }}
            contentClassName="flex h-[104px] w-[104px] items-center justify-center"
          >
            <Mark size={44} gradient />
          </LiquidGlass>
        </motion.div>
      </motion.div>
    </div>
  );
}
