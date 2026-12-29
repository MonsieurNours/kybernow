/** Version de l'installateur (Cargo.toml), injectée par Vite. */
declare const __APP_VERSION__: string

/** Posés par l'installateur (vue web) ; absents dans un navigateur. */
interface Window {
  ipc?: { postMessage(message: string): void }
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  __knReceive?: (event: any) => void
  /** Langue du système (« fr », « en »). */
  __knLang?: string
}
