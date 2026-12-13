"use client";

import { useEffect } from "react";
import { links } from "@mirlow/i18n";
import { downloadUrl } from "@/lib/site";

const providers = [
  ["chatgpt", "chatgpt.com", "chat.openai.com"],
  ["perplexity", "perplexity.ai"],
  ["gemini", "gemini.google.com"],
  ["copilot", "copilot.microsoft.com"],
  ["claude", "claude.ai"],
] as const;

let checked = false;

export function Metrics() {
  useEffect(() => {
    if (process.env.NEXT_PUBLIC_EVENTS !== "1" || navigator.doNotTrack === "1" ||
      ("globalPrivacyControl" in navigator && navigator.globalPrivacyControl)) return;

    function count(event: string) {
      void fetch("/api/events", {
        method: "POST", body: event, credentials: "omit", referrerPolicy: "no-referrer",
        keepalive: true, mode: "same-origin",
      }).catch(() => {});
    }

    if (!checked) {
      checked = true;
      const source = new URLSearchParams(location.search).get("utm_source")?.toLowerCase();
      const host = document.referrer ? new URL(document.referrer).hostname : "";
      const provider = providers.find(([name, ...domains]) =>
        source === name || domains.some(domain => source === domain || host === domain || host.endsWith("." + domain)));
      const navigation = performance.getEntriesByType("navigation")[0] as PerformanceNavigationTiming | undefined;
      if (provider && (!navigation || navigation.type === "navigate")) count("arrival." + provider[0]);
    }

    function click(event: MouseEvent) {
      if (!event.isTrusted || event.defaultPrevented || event.button > 1) return;
      const anchor = event.target instanceof Element && event.target.closest("a");
      if (!anchor) return;
      if (anchor.href === links.downloadLinux) count("click.linux");
      if (anchor.href === new URL(downloadUrl, location.origin).href) count("click.windows");
    }
    document.addEventListener("click", click);
    document.addEventListener("auxclick", click);
    return () => {
      document.removeEventListener("click", click);
      document.removeEventListener("auxclick", click);
    };
  }, []);
  return null;
}
