import { api } from "./api";
import type { PhonePage } from "./bindings/PhonePage";
import { locale, t } from "./i18n";
import { ui } from "./ui.svelte";

/** What a phone signs in to (UX audit 2026-11-17). */
export type PhoneKind = "steam" | "cheevos";

export type SignIn = {
  /** Steam: no Steam client is signed in here, so the profile must be given. */
  needsAccount?: boolean;
  /** After a sign-in (by phone or typed here). */
  done?: () => void;
};

/** The phone page in the interface's language. */
export function phonePage(kind: PhoneKind, needsAccount = false): PhonePage {
  const common = {
    lang: locale(),
    submit: t("phone.page.submit"),
    done: t("phone.page.done"),
    failed: t("phone.page.failed"),
    closed: t("phone.page.closed"),
  };
  if (kind === "steam") {
    return {
      ...common,
      title: "Steam",
      intro: t("phone.page.steam.intro"),
      links: [{ label: t("phone.page.steam.get_key"), url: "https://steamcommunity.com/dev/apikey" }],
      fields: [
        { name: "key", label: t("store.steam.key"), secret: true, optional: false },
        {
          name: "account",
          label: t("phone.page.steam.account"),
          hint: t("phone.page.steam.account_hint"),
          secret: false,
          optional: !needsAccount,
        },
      ],
    };
  }
  return {
    ...common,
    title: "RetroAchievements",
    intro: t("phone.page.cheevos.intro"),
    links: [{ label: t("phone.page.cheevos.get_key"), url: "https://retroachievements.org/settings" }],
    fields: [
      { name: "user", label: t("cheevos.user"), secret: false, optional: false },
      { name: "key", label: t("cheevos.key"), secret: true, optional: false },
      { name: "password", label: t("cheevos.password"), secret: true, optional: false },
    ],
  };
}

/** Sign in to Steam or RetroAchievements: a QR code for the phone first, typing here as a fallback. */
export async function signIn(kind: PhoneKind, opts: SignIn = {}): Promise<void> {
  // Already on the phone: no code to scan, the keyboard is right there.
  if (ui.touchOnly && ui.capabilities?.platform === "android") return typeHere(kind, opts);
  try {
    const info = await api.phoneFormStart(kind, phonePage(kind, opts.needsAccount));
    await ui.openModal({
      kind: "phone",
      form: kind,
      title: t(kind === "steam" ? "store.steam.connect" : "cheevos.account"),
      info,
      typeHere: () => typeHere(kind, opts),
      done: opts.done,
    });
  } catch (e) {
    // No local network (or the port refused): the long way, on this screen.
    ui.notify(String(e).includes("no_network") ? t("phone.no_network") : ui.errorText(e));
    await typeHere(kind, opts);
  }
}

/** The text after a sign-in, for the toast. */
export function doneText(kind: PhoneKind, games?: number): string {
  return kind === "steam" ? t("store.steam.connected", { n: games ?? 0 }) : t("cheevos.login.done");
}

async function finished(kind: PhoneKind, games: number | undefined, opts: SignIn): Promise<void> {
  await ui.closeModal();
  ui.settingsVersion++;
  ui.notify(doneText(kind, games));
  opts.done?.();
}

async function failed(e: unknown): Promise<void> {
  await ui.closeModal();
  ui.notify(ui.errorText(e));
}

/** The on-screen keyboard way, one field after the other. */
export async function typeHere(kind: PhoneKind, opts: SignIn = {}): Promise<void> {
  if (kind === "steam") {
    const connect = async (key: string, account: string | null) => {
      try {
        const n = await ui.withSecretFallback(() => api.steamConnect(key, account));
        await finished("steam", n, opts);
      } catch (e) {
        await failed(e);
      }
    };
    await ui.askText(
      t("store.steam.key"),
      "",
      (key) =>
        opts.needsAccount
          ? ui.askText(t("phone.page.steam.account"), "", (account) => connect(key, account), {
              hint: t("phone.page.steam.account_hint"),
              max: 120,
            })
          : connect(key, null),
      { hint: t("store.steam.key_hint"), secret: true },
    );
    return;
  }
  await ui.askText(t("cheevos.user"), "", (user) =>
    ui.askText(
      t("cheevos.key"),
      "",
      (key) =>
        ui.askText(
          t("cheevos.password"),
          "",
          async (password) => {
            try {
              await ui.withSecretFallback(() => api.cheevosLogin(user, key, password));
              await finished("cheevos", undefined, opts);
            } catch (e) {
              await failed(e);
            }
          },
          { secret: true },
        ),
      { hint: t("cheevos.key_hint") },
    ),
  );
}
