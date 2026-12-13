import type { Locale } from "@mirlow/i18n";

// The guides' addresses, apart from their text: this file is small enough to
// be imported anywhere, including the language switcher in the browser.

export const guideIds = ["iphone", "android", "control", "gaming", "obs", "benchmark", "airplay", "ipad", "not-showing", "black-screen", "built-in", "audio", "lag", "no-wifi", "safe", "airserver", "reflector", "apowermirror", "letsview"] as const;
export type GuideId = (typeof guideIds)[number];

/** The folder the guides live in, per language: `/guides/` and `/pt/guias/`. */
export const guidesSegment: Record<Locale, string> = { en: "guides", pt: "guias" };

/** Each guide's address in each language, written the way people search for it. */
export const guideSlugs: Record<GuideId, Record<Locale, string>> = {
  iphone: { en: "mirror-iphone-to-pc", pt: "espelhar-iphone-no-pc" },
  control: { en: "control-iphone-from-pc", pt: "controlar-iphone-no-pc" },
  gaming: { en: "mirror-mobile-games-to-pc", pt: "jogar-telemovel-no-pc" },
  obs: { en: "stream-iphone-to-obs", pt: "transmitir-iphone-no-obs" },
  benchmark: { en: "latency-benchmark", pt: "teste-de-latencia" },
  airserver: { en: "mirlow-vs-airserver", pt: "mirlow-vs-airserver" },
  reflector: { en: "mirlow-vs-reflector", pt: "mirlow-vs-reflector" },
  apowermirror: { en: "mirlow-vs-apowermirror", pt: "mirlow-vs-apowermirror" },
  letsview: { en: "mirlow-vs-letsview", pt: "mirlow-vs-letsview" },
  android: { en: "mirror-android-to-pc", pt: "espelhar-android-no-pc" },
  airplay: { en: "airplay-receiver-for-windows", pt: "airplay-para-windows" },
  ipad: { en: "mirror-ipad-to-pc", pt: "espelhar-ipad-no-pc" },
  "not-showing": {
    en: "pc-not-showing-in-screen-mirroring",
    pt: "pc-nao-aparece-na-projecao-do-ecra",
  },
  "black-screen": {
    en: "black-screen-when-mirroring-iphone",
    pt: "ecra-preto-ao-espelhar-iphone",
  },
  "built-in": { en: "does-windows-support-airplay", pt: "o-windows-tem-airplay" },
  audio: { en: "play-iphone-audio-on-pc", pt: "ouvir-som-do-iphone-no-pc" },
  lag: { en: "screen-mirroring-lag-iphone-to-pc", pt: "projecao-do-ecra-lenta-iphone-pc" },
  "no-wifi": {
    en: "mirror-iphone-to-pc-without-wifi-or-usb",
    pt: "espelhar-iphone-no-pc-sem-wifi-ou-usb",
  },
  safe: { en: "is-screen-mirroring-safe", pt: "espelhar-o-ecra-e-seguro" },
};

export function isGuideId(value: string): value is GuideId {
  return (guideIds as readonly string[]).includes(value);
}

export function guideIdFromSlug(locale: Locale, slug: string): GuideId | undefined {
  return guideIds.find((id) => guideSlugs[id][locale] === slug);
}
