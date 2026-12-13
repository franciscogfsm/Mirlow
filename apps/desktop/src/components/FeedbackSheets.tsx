import { links, news } from "@mirlow/i18n";
import { getVersion } from "@tauri-apps/api/app";
import { api as linkApi } from "../lib/api";
import { Coffee, Send, Share2, Star } from "lucide-react";
import { animate, motion, useMotionValue, useReducedMotion, useTransform } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { useI18n } from "../lib/i18n";
import { GlassButton } from "./controls";
import { Sheet } from "./Sheet";
import { WELCOME_KEY } from "./WelcomeSheet";

const VERSION_KEY = "mirlow.lastVersion";
const SESSIONS_KEY = "mirlow.sessions";
const ASKED_KEY = "mirlow.askedLove";
// A new key per milestone, so people who saw the 1,000 note get the 2,000 one too.
const SUPPORT_KEY = "mirlow.thanks2000Seen";
/**
 * FormSubmit turns a message typed in the app into an email to this address.
 * It delivers once the address has been activated from the first email
 * FormSubmit sends. (Gmail, because the university's server never got it.)
 */
const FEEDBACK_URL = "https://formsubmit.co/ajax/martinsfrancisco2005@gmail.com";
/** Sessions before asking whether Mirlow is any good: enough to have an opinion. */
const SESSIONS_BEFORE_ASKING = 4;

function read(key: string) {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function write(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {}
}

let thanksPending: boolean | undefined;
/**
 * Whether the milestone thank-you opens with the app, in place of the welcome and
 * what's-new notes. Read once, before the sheet marks itself seen; without
 * storage it never shows, rather than on every launch.
 */
export function thanksAtLaunch() {
  if (thanksPending === undefined) {
    try {
      thanksPending = localStorage.getItem(SUPPORT_KEY) !== "1";
    } catch {
      thanksPending = false;
    }
  }
  return thanksPending;
}

/** "1.10.2" -> "1.10": patch releases are fixes, not news. */
const feature = (version: string) => version.split(".").slice(0, 2).join(".");

/** A release that made Mirlow faster says by how much: delay before and after, in ms. */
const speed = (news as { speed?: { before: number; after: number } }).speed;

/** A streak of light that crosses its parent once (which needs `relative overflow-hidden`). */
function Streak({ delay }: { delay: number }) {
  return (
    <motion.span
      aria-hidden="true"
      className="pointer-events-none absolute inset-y-0 left-0 w-1/3 -skew-x-12 bg-linear-to-r from-transparent via-ink/25 to-transparent"
      initial={{ x: "-120%" }}
      animate={{ x: "420%" }}
      transition={{ delay, duration: 0.9, ease: [0.65, 0, 0.35, 1] }}
    />
  );
}

const SETTLE = [0.16, 1, 0.3, 1] as const;

/**
 * The speed-up, shown rather than told: the delay counts down from before to
 * after while the "now" bar shrinks against the "before" one.
 */
function SpeedHero({ before, after }: { before: number; after: number }) {
  const { t, format } = useI18n();
  const w = t.feedback.whatsNew;
  const still = useReducedMotion();
  const count = useMotionValue(still ? after : before);
  const shown = useTransform(count, (value) => Math.round(value));
  const timing = { delay: 0.45, duration: 1.9, ease: SETTLE };

  useEffect(() => {
    if (still) return;
    const run = animate(count, after, timing);
    return () => run.stop();
  }, []);

  return (
    <div className="pb-5 pt-1 text-center">
      <p className="text-[12.5px] text-soft">{w.trip}</p>
      <p className="mt-0.5 text-[40px] font-semibold leading-none tracking-[-0.05em] tabular-nums">
        <motion.span>{shown}</motion.span>
        <span className="ml-1.5 text-[22px] font-medium tracking-normal text-soft">ms</span>
      </p>
      <div className="mx-auto mt-5 max-w-[19rem] space-y-2 text-[12px] text-soft">
        <div className="flex items-center gap-3">
          <span className="w-12 text-left">{w.before}</span>
          <div className="h-1.5 flex-1 rounded-full bg-line-strong" />
          <span className="w-14 text-right tabular-nums">{before} ms</span>
        </div>
        <div className="flex items-center gap-3">
          <span className="w-12 text-left text-ink">{w.now}</span>
          <div className="h-1.5 flex-1">
            <motion.div
              className="h-full rounded-full bg-ink"
              initial={{ width: still ? `${(after / before) * 100}%` : "100%" }}
              animate={{ width: `${(after / before) * 100}%` }}
              transition={timing}
            />
          </div>
          <span className="w-14 text-right tabular-nums text-ink">
            <motion.span>{shown}</motion.span> ms
          </span>
        </div>
      </div>
      <motion.p
        className="relative mx-auto mt-5 w-fit overflow-hidden rounded-full border border-line px-4 py-1.5 text-[13px] font-medium"
        initial={still ? false : { opacity: 0, y: 10, filter: "blur(6px)" }}
        animate={{ opacity: 1, y: 0, filter: "blur(0px)" }}
        transition={{ delay: 2.1, duration: 0.8, ease: SETTLE }}
      >
        {format(w.faster, { times: String(Math.round(before / after)) })}
        {!still && <Streak delay={2.7} />}
      </motion.p>
    </div>
  );
}

/**
 * Once per feature release, after the updater has installed it: what changed,
 * and where to ask for what comes next. While the milestone thank-you is up it
 * waits, and comes once that is closed.
 */
function WhatsNewSheet({ waiting }: { waiting: boolean }) {
  const { t, format, locale } = useI18n();
  const w = t.feedback.whatsNew;
  const [version, setVersion] = useState<string | null>(null);
  // Only this release's list: an older one would describe changes the user already had.
  const current = version !== null && news.version === feature(version);
  const items = current ? news[locale] : [];

  useEffect(() => {
    void getVersion().then((current) => {
      const last = read(VERSION_KEY);
      write(VERSION_KEY, current);
      // A new install gets the welcome note instead. Before 1.10 no version was
      // recorded, so a welcome already seen means this is an update.
      const updated = last ? feature(last) !== feature(current) : read(WELCOME_KEY) === "1";
      // Everyone who gets the thank-you at launch, new installs too, sees what is new after it.
      if (updated || thanksAtLaunch()) setVersion(current);
    }, () => {});
  }, []);

  const close = () => setVersion(null);
  return (
    <Sheet
      open={version !== null && !waiting}
      onOpenChange={(open) => !open && close()}
      title={format(w.title, { version: version ?? "" })}
      closeLabel={t.settings.close}
    >
      {current && speed && <SpeedHero before={speed.before} after={speed.after} />}
      {items.length === 0 && <p className="pt-2 text-[14px] leading-relaxed text-soft">{w.updated}</p>}
      {items.length > 0 && (
        <ul className="mt-2 space-y-2.5 text-[14px] leading-relaxed">
          {items.map((item) => (
            <li key={item} className="flex gap-3">
              <span className="mt-[0.6em] size-1.5 shrink-0 rounded-full bg-ink" aria-hidden="true" />
              <span>{item}</span>
            </li>
          ))}
        </ul>
      )}
      <p className="mt-5 text-[14px] leading-relaxed text-soft">{w.ask}</p>
      <div className="mt-6 flex flex-wrap gap-2">
        <GlassButton tone="accent" onClick={() => void linkApi.openLink(links.idea)}>
          {t.feedback.idea}
        </GlassButton>
        <GlassButton onClick={() => version && void linkApi.openLink(links.changes(version))}>{w.changes}</GlassButton>
        <GlassButton onClick={close}>{w.close}</GlassButton>
      </div>
    </Sheet>
  );
}

/**
 * Asked once, after a few mirroring sessions have ended: happy people are
 * pointed at a star and a share, unhappy ones at somewhere to say why.
 */
function LoveSheet({ mirroring }: { mirroring: boolean }) {
  const { t } = useI18n();
  const l = t.feedback.love;
  const [step, setStep] = useState<"closed" | "ask" | "yes" | "no">("closed");
  const [copied, setCopied] = useState(false);
  const was = useRef(mirroring);

  useEffect(() => {
    const started = mirroring && !was.current;
    const ended = !mirroring && was.current;
    was.current = mirroring;
    if (started) write(SESSIONS_KEY, String(Number(read(SESSIONS_KEY) ?? 0) + 1));
    if (ended && read(ASKED_KEY) !== "1" && Number(read(SESSIONS_KEY) ?? 0) >= SESSIONS_BEFORE_ASKING) {
      write(ASKED_KEY, "1");
      setStep("ask");
    }
  }, [mirroring]);

  const title = step === "yes" ? l.yesTitle : step === "no" ? l.noTitle : l.title;
  return (
    <Sheet
      open={step !== "closed"}
      onOpenChange={(open) => !open && setStep("closed")}
      title={title}
      closeLabel={t.settings.close}
    >
      {step === "yes" && <p className="pt-2 text-[14px] leading-relaxed text-soft">{l.yesBody}</p>}
      {step === "no" && <p className="pt-2 text-[14px] leading-relaxed text-soft">{l.noBody}</p>}
      <div className="mt-6 flex flex-wrap gap-2">
        {step === "ask" && (
          <>
            <GlassButton tone="accent" onClick={() => setStep("yes")}>
              {l.yes}
            </GlassButton>
            <GlassButton onClick={() => setStep("no")}>{l.no}</GlassButton>
          </>
        )}
        {step === "yes" && (
          <>
            <GlassButton tone="accent" onClick={() => void linkApi.openLink(links.repository)}>
              {l.star}
            </GlassButton>
            <GlassButton
              onClick={() =>
                void navigator.clipboard.writeText(links.website).then(() => setCopied(true), () => {})
              }
            >
              {copied ? l.copied : l.share}
            </GlassButton>
          </>
        )}
        {step === "no" && (
          <>
            <GlassButton tone="accent" onClick={() => void linkApi.openLink(links.bug)}>
              {t.feedback.bug}
            </GlassButton>
            <GlassButton onClick={() => void linkApi.openLink(links.idea)}>{t.feedback.idea}</GlassButton>
          </>
        )}
      </div>
    </Sheet>
  );
}

// Twice the 1,000 show for 2,000: about six seconds of bursts, the last ones softer.
const BURSTS = [
  { x: 18, y: 42, delay: 0.45 },
  { x: 82, y: 34, delay: 0.6 },
  { x: 50, y: 8, delay: 0.9 },
  { x: 8, y: 18, delay: 1.15 },
  { x: 92, y: 62, delay: 1.4 },
  { x: 30, y: 70, delay: 1.7 },
  { x: 70, y: 12, delay: 2.0 },
  { x: 86, y: 20, delay: 2.3 },
  { x: 14, y: 75, delay: 2.65 },
  { x: 62, y: 66, delay: 3.0 },
  { x: 38, y: 14, delay: 3.35 },
  { x: 95, y: 40, delay: 3.7 },
  { x: 5, y: 48, delay: 4.1 },
  { x: 76, y: 72, delay: 4.5 },
  { x: 24, y: 6, delay: 4.95 },
  { x: 55, y: 50, delay: 5.4 },
];
const SPARKS = 18;

/** Quiet bursts of dots behind the number, once each time the sheet opens. */
function Fireworks() {
  return (
    <div aria-hidden="true" className="pointer-events-none absolute inset-0">
      {BURSTS.map((burst, b) =>
        Array.from({ length: SPARKS }, (_, i) => {
          const angle = (i / SPARKS) * Math.PI * 2 + b;
          const reach = 30 + (i % 3) * 9;
          return (
            <motion.span
              key={`${b}-${i}`}
              className="absolute size-[3px] rounded-full bg-ink"
              style={{ left: `${burst.x}%`, top: `${burst.y}%` }}
              initial={{ x: 0, y: 0, opacity: 0, scale: 1 }}
              // A little drop at the end, like gravity.
              animate={{
                x: Math.cos(angle) * reach,
                y: Math.sin(angle) * reach + 12,
                opacity: [0, b < 8 ? 0.9 : 0.6, 0],
                scale: [1.4, 1, 0.3],
              }}
              transition={{ delay: burst.delay, duration: 2, ease: [0.16, 1, 0.3, 1] }}
            />
          );
        }),
      )}
    </div>
  );
}

/**
 * The milestone, what's new, and a note from the maker asking for a share and
 * a word back. Opens with the app once per PC, and stays reachable from Settings.
 */
export function SupportSheet({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
  const { t, format, locale } = useI18n();
  const s = t.feedback.support;
  const still = useReducedMotion();
  const [message, setMessage] = useState("");
  const [email, setEmail] = useState("");
  const [sending, setSending] = useState(false);
  const [sent, setSent] = useState(false);
  const [failed, setFailed] = useState(false);
  const [copied, setCopied] = useState(false);
  const textbox = useRef<HTMLTextAreaElement>(null);

  const send = async () => {
    if (sending || !message.trim()) return;
    setSending(true);
    setFailed(false);
    try {
      const version = await getVersion().catch(() => "?");
      const response = await fetch(FEEDBACK_URL, {
        method: "POST",
        headers: { "Content-Type": "application/json", Accept: "application/json" },
        body: JSON.stringify({
          _subject: `Mirlow ${version}: a message from someone using it`,
          _template: "box",
          message: message.trim(),
          // Becomes the reply-to, so answering the email answers them.
          ...(email.trim() && { email: email.trim() }),
          version,
          language: locale,
        }),
      });
      // FormSubmit answers "true" as a string.
      const result = (await response.json()) as { success?: string | boolean };
      if (String(result.success) !== "true") throw new Error("not sent");
      setSent(true);
    } catch {
      // The text stays in the box, so nothing they wrote is lost.
      setFailed(true);
    } finally {
      setSending(false);
    }
  };

  useEffect(() => {
    if (!open) return;
    write(SUPPORT_KEY, "1");
    // It says what the welcome note says, so a new install needs only this.
    write(WELCOME_KEY, "1");
  }, [open]);

  return (
    <Sheet open={open} onOpenChange={onOpenChange} title={s.title} closeLabel={t.settings.close}>
      <div className="relative overflow-x-clip pb-3 pt-0 text-center">
        {!still && <Fireworks />}
        <p className="text-[40px] font-semibold leading-none tracking-[-0.05em] tabular-nums">
          <span className="sr-only">{s.milestone}</span>
          <span aria-hidden="true">
            {Array.from(s.milestone).map((digit, index) => (
              <motion.span
                key={index}
                className="inline-block"
                initial={still ? false : { opacity: 0, y: 26, filter: "blur(8px)" }}
                animate={{ opacity: 1, y: 0, filter: "blur(0px)" }}
                transition={{ delay: 0.12 + index * 0.07, duration: 0.7, ease: [0.16, 1, 0.3, 1] }}
              >
                {digit}
              </motion.span>
            ))}
          </span>
        </p>
        <p className="mt-1 text-[13px] font-medium">{s.unit}</p>
      </div>
      <div className="space-y-1.5 border-t border-line pt-3 text-[13px] leading-normal text-soft">
        {s.body.map((line) => (
          <p key={line}>{line}</p>
        ))}
      </div>
      {/* The ask, in its own box so it reads as a choice and not small print. */}
      <div className="mt-3 flex items-center justify-between gap-3 rounded-xl border border-line py-1.5 pl-3.5 pr-1.5">
        <p className="text-[13px] font-medium">{s.keepFree}</p>
        <GlassButton tone="accent" className="shrink-0 whitespace-nowrap" onClick={() => void linkApi.openLink(links.coffee)}>
          <Coffee size={15} aria-hidden="true" />
          {s.coffee}
        </GlassButton>
      </div>
      {sent ? (
        <p className="mt-6 text-[14px] font-medium" role="status">
          {s.sent}
        </p>
      ) : (
        <form
          className="mt-3 space-y-2"
          onSubmit={(event) => {
            event.preventDefault();
            void send();
          }}
        >
          {/* A tap starts the message for them: a blank box is the hardest part. */}
          <div className="flex flex-wrap gap-1.5">
            {s.starters.map((starter) => (
              <button
                key={starter}
                type="button"
                onClick={() => {
                  // Swaps one untouched starter for another, but never overwrites their own words.
                  setMessage((text) =>
                    !text.trim() || s.starters.some((other) => text === `${other}. `) ? `${starter}. ` : text,
                  );
                  requestAnimationFrame(() => {
                    const box = textbox.current;
                    box?.focus();
                    box?.setSelectionRange(box.value.length, box.value.length);
                  });
                }}
                className="rounded-full border border-line px-2.5 py-0.5 text-[12px] text-soft transition-colors hover:border-line-strong hover:text-ink"
              >
                {starter}
              </button>
            ))}
          </div>
          <textarea
            ref={textbox}
            aria-label={s.placeholder}
            value={message}
            maxLength={4000}
            rows={1}
            placeholder={s.placeholder}
            onChange={(event) => setMessage(event.target.value)}
            className="block max-h-28 w-full resize-none rounded-xl field-sizing-content border border-line-strong bg-raised/60 px-3.5 py-2 text-[13.5px] leading-relaxed outline-none transition-colors placeholder:text-faint focus:border-accent"
          />
          {/* Asked only once there is something to reply to, so the box looks like one step. */}
          {message.trim() && (
            <motion.input
              type="email"
              aria-label={s.email}
              value={email}
              maxLength={200}
              autoComplete="email"
              placeholder={s.email}
              onChange={(event) => setEmail(event.target.value)}
              initial={still ? false : { opacity: 0, y: -4 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.35, ease: SETTLE }}
              className="h-9 w-full rounded-xl border border-line-strong bg-raised/60 px-3.5 text-[14px] outline-none transition-colors placeholder:text-faint focus:border-accent"
            />
          )}
          {failed && (
            <p className="text-[12.5px] text-warn" role="alert">
              {format(s.failed, { email: links.email })}
            </p>
          )}
        </form>
      )}
      <div className="mt-2.5 flex flex-wrap items-center gap-1.5">
        {!sent && (
          <GlassButton tone="accent" disabled={sending || !message.trim()} onClick={() => void send()}>
            <Send size={15} aria-hidden="true" />
            {sending ? s.sending : s.send}
          </GlassButton>
        )}
        <GlassButton
          onClick={() => void navigator.clipboard.writeText(links.website).then(() => setCopied(true), () => {})}
        >
          <Share2 size={15} aria-hidden="true" />
          {copied ? t.welcome.copied : s.share}
        </GlassButton>
        <GlassButton onClick={() => void linkApi.openLink(links.repository)}>
          <Star size={15} aria-hidden="true" />
          {s.star}
        </GlassButton>
      </div>
    </Sheet>
  );
}

export function FeedbackSheets({ mirroring, thanksOpen }: { mirroring: boolean; thanksOpen: boolean }) {
  return (
    <>
      <WhatsNewSheet waiting={thanksOpen} />
      <LoveSheet mirroring={mirroring} />
    </>
  );
}
