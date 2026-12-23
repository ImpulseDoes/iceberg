import { Channel, invoke } from "@tauri-apps/api/core"
import { getCurrentWindow } from "@tauri-apps/api/window"
import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { Backdrop } from "./backdrop"
import { Browse } from "./browse"
import { buildCatalog, groupFamilies, LOADERS, type Loader, type Raw, type Version } from "./catalog"
import { Hint } from "./hint"
import { Home, type Slot } from "./home"
import type { Install } from "./installed"
import { Close, Gear, Mark, Maximize, Minimize } from "./icons"
import type { Run, Step } from "./play"
import { BLUR, Preferences, type Machine, type Prefs } from "./prefs"
import { Profile, useProfile, Who } from "./profile"
import { Settings } from "./settings"
import { Versions } from "./versions"

export type Pick = {
  id: string,
  loader: Loader,
}

type Saved = {
  picks: Record<string, Pick>,
  selected: string,
}

const PAGES = ["Home", "Versions", "Browse"] as const
export type Page = (typeof PAGES)[number] | "Settings" | "Account"
const KEY = "iceberg.home"
const PLACES: Partial<Record<Page, string>> = { Home: "In the launcher", Versions: "Browsing versions", Settings: "In the settings", Account: "In the launcher" }

function restore(): Saved | null {

  try {

    const s = JSON.parse(localStorage.getItem(KEY) ?? "null") as Saved | null

    return s?.picks && s.selected ? s : null

  } catch {

    return null

  }

}

const defaultLoader = (v: Version, wanted: Loader = "Fabric"): Loader => (v.loaders.includes(wanted) ? wanted : (v.loaders[1] ?? "Vanilla"))

export function App() {

  const [page, setPage] = useState<Page>("Home")
  const [raw, setRaw] = useState<Raw>()
  const [error, setError] = useState<string>()
  const [saved, setSaved] = useState<Saved | null>(restore)
  const [toast, setToast] = useState({ text: "", on: false })
  const [machine, setMachine] = useState<Machine>()
  const [run, setRun] = useState<Run>()
  const timer = useRef(0)
  const self = useProfile()
  const prefs = machine?.values

  const load = useCallback(() => {

    setError(undefined)

    invoke<Raw>("catalog", { fresh: false })
      .then((known) => {

        setRaw(known)

        return invoke<Raw | null>("catalog", { fresh: true })

      })
      .then((next) => next && setRaw(next))
      .catch((e) => setError(String(e)))

  }, [])

  useEffect(load, [load])

  const measure = useCallback(() => {

    invoke<Machine>("settings").then(setMachine, (e) => notify(String(e)))

  }, [])

  useEffect(measure, [measure])

  useEffect(() => {

    if (PLACES[page]) invoke("presence", { place: PLACES[page] }).catch(() => { })

  }, [page])

  useEffect(() => {

    if (!prefs) return

    const root = document.documentElement

    root.style.setProperty("--blur", BLUR[prefs.blur] ?? BLUR.Normal)
    root.style.setProperty("--ui", `${(parseFloat(prefs.scale) || 100) / 100}`)
    root.toggleAttribute("data-still", !prefs.motion)

  }, [prefs])

  const prefer = async (next: Partial<Prefs>) => {

    if (!machine) return

    const values = { ...machine.values, ...next }

    setMachine({ ...machine, values })

    try {

      await invoke("save_settings", { values })

    } catch (e) {

      notify(String(e))

    }

    if (next.minecraft !== undefined) look()

  }

  const versions = useMemo(() => (raw ? buildCatalog(raw).versions : []), [raw])
  const byId = useMemo(() => new Map(versions.map((v) => [v.id, v])), [versions])
  const [found, setFound] = useState<{ game: string, loader: Loader }[]>([])

  const look = useCallback(() => {

    invoke<typeof found>("installed").then(setFound, () => { })

  }, [])

  useEffect(() => {

    look()
    addEventListener("focus", look)

    return () => removeEventListener("focus", look)

  }, [look])

  const installs = useMemo(() => {

    const known = found.flatMap(({ game, loader }): Install[] => (byId.has(game) ? [{ version: byId.get(game)!, loader }] : []))

    return known.sort((a, b) => +b.version.date - +a.version.date || LOADERS.indexOf(b.loader) - LOADERS.indexOf(a.loader))

  }, [found, byId])

  const shelf = useMemo<Slot[]>(() => {

    const slot = (family: string, newest: Version, all: Version[]): Slot => {

      const pick = saved?.picks[family]
      const version = (pick && byId.get(pick.id)) ?? newest
      const loader = pick && version.loaders.includes(pick.loader) ? pick.loader : defaultLoader(version, prefs?.loader)
      const versions = all.includes(version) ? all : [...all, version].sort((a, b) => +b.date - +a.date)

      return { id: version.id, loader, family, version, versions }

    }

    const cards = groupFamilies(versions.filter((v) => v.kind === "release")).map((f) => slot(f.name, f.versions[0], f.versions))
    const extra = saved && !cards.some((c) => c.family === saved.selected) && byId.get(saved.picks[saved.selected]?.id)

    if (!extra) return cards

    const siblings = versions.filter((v) => v.family === extra.family && v.kind === extra.kind)

    return [...cards, slot(extra.family, extra, siblings)].sort((a, b) => +b.version.date - +a.version.date)

  }, [saved, versions, byId, prefs?.loader])

  const pick = shelf.find((c) => c.family === saved?.selected) ?? shelf[0]

  const save = (s: Saved) => {

    setSaved(s)

    try {

      localStorage.setItem(KEY, JSON.stringify(s))

    } catch { }

  }

  const notify = (text: string) => {

    setToast({ text, on: true })
    clearTimeout(timer.current)

    timer.current = window.setTimeout(() => setToast({ text, on: false }), 3200)

  }

  const select = (family: string, next?: Pick) => save({ selected: family, picks: next ? { ...saved?.picks, [family]: next } : { ...saved?.picks } })

  const setLoader = (loader: Loader) => select(pick.family, { id: pick.id, loader })

  const choose = (v: Version) => {

    const { loader: wanted } = shelf.find((c) => c.family === v.family) ?? pick
    const loader = v.loaders.includes(wanted) ? wanted : defaultLoader(v, prefs?.loader)

    select(v.family, { id: v.id, loader })
    setPage("Home")

  }

  const take = (i: Install) => select(i.version.family, { id: i.version.id, loader: i.loader })

  const launch = async ({ id, loader }: Pick) => {

    if (loader !== "Iceberg") return notify("Only Iceberg can launch for now. It runs on 1.21.11.")
    if (run) return notify("The game is already running.")

    const tell = new Channel<Step>((step) => setRun({ id, loader, ...step }))

    setRun({ id, loader, stage: "Checking", percent: null })

    await invoke("launch", { game: id, loader, tell }).catch((e) => notify(String(e)))

    setRun(undefined)
    look()

  }

  const win = getCurrentWindow()

  return (
    <Preferences value={prefs}>
      <header data-tauri-drag-region>
        <div className="brand" data-tauri-drag-region>
          <Mark />
          <span>iceberg</span>
        </div>
        <nav data-tauri-drag-region>
          {PAGES.map((p) => (
            <button key={p} aria-current={page === p ? "page" : undefined} onClick={() => setPage(p)}>
              {p}
            </button>
          ))}
        </nav>
        <div className="controls">
          <button className="gear" aria-label="Settings" aria-current={page === "Settings" ? "page" : undefined} data-hint="Settings" data-hint-side="bottom" onClick={() => (measure(), setPage("Settings"))}>
            <Gear />
          </button>
          <Who account={self.account} open={page === "Account"} onOpen={() => setPage("Account")} />
          <button aria-label="Minimize" onClick={() => win.minimize()}>
            <Minimize />
          </button>
          <button aria-label="Maximize" onClick={() => win.toggleMaximize()}>
            <Maximize />
          </button>
          <button aria-label="Close" className="close" onClick={() => win.close()}>
            <Close />
          </button>
        </div>
      </header>

      {pick && <Backdrop art={pick.version.art} deep={page !== "Home"} />}
      {page === "Account" ? (
        <Profile {...self} />
      ) : page === "Settings" ? (
        machine && <Settings machine={machine} onChange={prefer} onReload={measure} onNotify={notify} />
      ) : pick ? (
        <>
          {page === "Home" && (
            <Home
              shelf={shelf}
              pick={pick}
              total={versions.length}
              run={run}
              onSelect={select}
              onVersion={choose}
              onLoader={setLoader}
              onAll={() => setPage("Versions")}
              onLaunch={() => launch(pick)}
            />
          )}
          {page === "Versions" && (
            <Versions
              versions={versions}
              selected={pick.id}
              onChoose={choose}
              shelf={{
                installs,
                picks: saved?.picks ?? {},
                selected: pick.family,
                run,
                onPick: take,
                onView: (i) => (take(i), setPage("Home")),
                onLaunch: (i) => (take(i), launch({ id: i.version.id, loader: i.loader })),
              }}
            />
          )}
          {page === "Browse" && <Browse version={pick.version} versions={versions} loader={pick.loader} onLoader={setLoader} onNotify={notify} />}
        </>
      ) : (
        <main className="wait">
          <Mark />
          {error ? (
            <>
              <p>{error}</p>
              <button className="primary" onClick={load}>
                Try again
              </button>
            </>
          ) : (
            <p>Loading versions</p>
          )}
        </main>
      )}
      <div className="toast" role="status" data-on={toast.on ? "" : undefined}>
        {toast.text}
      </div>
      <Hint />
    </Preferences>
  )
}