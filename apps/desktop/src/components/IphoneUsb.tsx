import { Check } from "lucide-react";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { api, type IphoneUsbResult, type IphoneUsbStatus } from "../lib/api";
import { useI18n } from "../lib/i18n";
import { GlassButton } from "./controls";

/** How often to look again while setup is not finished: things change on the PC. */
const POLL_MS = 3000;

/**
 * Setting up iPhone mirroring over the cable, one step at a time: Apple's
 * app (Windows needs it to use the iPhone's cable modes), the iPhone plugged
 * in, then Mirlow's USB driver behind one Windows permission prompt. Steps
 * tick off as Windows reports them done.
 */
export function IphoneUsbSetting() {
  const { t } = useI18n();
  const u = t.settings.iphoneUsb;
  const [status, setStatus] = useState<IphoneUsbStatus | null>(null);
  const [working, setWorking] = useState(false);
  const [result, setResult] = useState<IphoneUsbResult | null>(null);

  const refresh = useCallback(() => api.iphoneUsbStatus().then(setStatus, () => {}), []);
  const ready = Boolean(status?.appleSupport && status.iphone && status.driver);

  useEffect(() => {
    void refresh();
    if (ready) return;
    const timer = window.setInterval(() => void refresh(), POLL_MS);
    return () => window.clearInterval(timer);
  }, [refresh, ready]);

  // Nothing to set up where Mirlow has no driver to install (not Windows).
  if (!status?.files) return null;

  const driver = async (install: boolean) => {
    setWorking(true);
    setResult(null);
    const outcome = await api.iphoneUsbDriver(install).catch((): IphoneUsbResult => "declined");
    setResult(install || outcome !== "done" ? outcome : null);
    await refresh();
    setWorking(false);
  };

  const steps: { text: string; done: boolean; action?: ReactNode }[] = [
    {
      text: status.appleSupport ? u.apple.done : u.apple.todo,
      done: status.appleSupport,
      action: !status.appleSupport && (
        <GlassButton tone="accent" onClick={() => void api.iphoneUsbGetApple()}>
          {u.apple.action}
        </GlassButton>
      ),
    },
    { text: status.iphone ? u.plug.done : u.plug.todo, done: status.iphone },
    {
      text: status.driver ? u.driver.done : u.driver.todo,
      done: status.driver,
      action: !status.driver && (
        <GlassButton
          tone="accent"
          onClick={() => void driver(true)}
          disabled={working || !status.appleSupport || !status.iphone}
        >
          {working ? u.driver.working : u.driver.action}
        </GlassButton>
      ),
    },
  ];

  const message = result && result !== "done" ? u.result[result] : null;

  return (
    <div className="border-b border-line py-4">
      <p className="text-[14px] font-medium">{u.label}</p>
      <p className="mt-0.5 text-[12.5px] leading-snug text-soft">{u.description}</p>
      <div className="mt-3 rounded-xl bg-raised/60 px-3.5 py-3 text-[12.5px] leading-snug" role="status">
        <p className="flex items-center gap-2 font-medium text-ink">
          <span className={`h-1.5 w-1.5 shrink-0 rounded-full ${ready ? "bg-mint" : "bg-faint animate-pulse"}`} />
          {ready ? u.ready : u.waiting}
        </p>
        <ol className="mt-2.5 space-y-2.5">
          {steps.map((step, index) => (
            <li key={index} className={`flex gap-2.5 ${step.done ? "text-faint" : "text-soft"}`}>
              <span
                className={`flex h-4.5 w-4.5 shrink-0 items-center justify-center rounded-full text-[10.5px] font-semibold ${
                  step.done ? "bg-mint/20 text-mint" : "bg-ink/10 text-ink"
                }`}
              >
                {step.done ? <Check size={11} strokeWidth={3} /> : index + 1}
              </span>
              <div className="min-w-0">
                <span>{step.text}</span>
                {step.action && <div className="mt-2">{step.action}</div>}
              </div>
            </li>
          ))}
        </ol>
        {message && <p className="mt-2.5 text-warn">{message}</p>}
        {status.driver && (
          <button
            type="button"
            disabled={working}
            onClick={() => void driver(false)}
            className="mt-2.5 cursor-pointer rounded-sm text-faint underline decoration-line-strong underline-offset-[3px] transition-colors hover:text-ink disabled:opacity-50"
          >
            {working ? u.driver.working : u.driver.remove}
          </button>
        )}
      </div>
    </div>
  );
}
