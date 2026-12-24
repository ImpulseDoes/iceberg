import { Channel, invoke } from "@tauri-apps/api/core"
import { getCurrentWindow } from "@tauri-apps/api/window"
import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { Backdrop } from "./backdrop"
import { Browse, type Tab } from "./browse"
import { buildCatalog, groupFamilies, LOADERS, usual, type Loader, type Raw, type Version } from "./catalog"
import { Hint } from "./hint"
import { Home, type Slot } from "./home"
import type { Install } from "./installed"
import { Close, Gear, Mark, Maximize, Minimize } from "./icons"
import { chosen, type Instance } from "./modrinth"
import type { Run, Step } from "./play"
import { BLUR, Preferences, type Machine, type Prefs } from "./prefs"
import { Profile, useProfile, Who } from "./profile"
import { Settings } from "./settings"
import { Stage } from "./stage"
import { Stats } from "./stats"
import { useUpdate } from "./update"
import { Versions } from "./versions"

export type Pick = {
  id: string,
  loader: Loader,
  instance?: string,
}

type Saved = {
  picks: Record<string, Pick>,
  selected: string,
}

const PAGES = ["Home", "Versions", "Browse", "Stats"] as const
export type Page = (typeof PAGES)[number] | "Settings" | "Account"
const KEY = "iceberg.home"
const PLACES: Partial<Record<Page, string>> = { Home: "In the launcher", Versions: "Browsing versions", Stats: "Looking at stats", Settings: "In the settings", Account: "In the launcher" }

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
  const [tab, setTab] = useState<Tab>("mod")
  const [raw, setRaw] = useState<Raw>()
  const [error, setError] = useState<string>()
  const [saved, setSaved] = useState<Saved | null>(restore)
  const [toast, setToast] = useState({ text: "", on: false })
  const [machine, setMachine] = useState<Machine>()
  const [run, setRun] = useState<Run>()
  const timer = useRef(0)
  const self = useProfile()
  const prefs = machine?.values
  const update = useUpdate(prefs?.updates, (text) => notify(text))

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
  const [instances, setInstances] = useState<Instance[]>()

  const look = useCallback(async () => {

    invoke<typeof found>("installed").then(setFound, () => { })

    await invoke<Instance[]>("instances").then(setInstances, () => setInstances((known) => known ?? []))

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

    const all = instances ?? []

    const slot = (family: string, newest: Version, choice: Version[]): Slot => {

      const pick = saved?.picks[family]
      const version = (pick && byId.get(pick.id)) ?? newest
      const loader = pick && version.loaders.includes(pick.loader) ? pick.loader : defaultLoader(version, prefs?.loader)
      const versions = choice.includes(version) ? choice : [...choice, version].sort((a, b) => +b.date - +a.date)
      const name = chosen(all, { game: version.id, loader })?.name ?? usual(version.id, loader)

      return { key: family, name, id: version.id, loader, family, version, versions }

    }

    const own = all.flatMap((i): Slot[] => {

      const version = i.own && byId.get(i.game)

      return version ? [{ key: `#${i.id}`, name: i.name, instance: i.id, id: i.game, loader: i.loader, family: version.family, version, versions: [] }] : []

    })

    const join = (cards: Slot[]) => [...cards.flatMap((c) => [c, ...own.filter((o) => o.family === c.family)]), ...own.filter((o) => !cards.some((c) => c.family === o.family))]

    const cards = groupFamilies(versions.filter((v) => v.kind === "release")).map((f) => slot(f.name, f.versions[0], f.versions))
    const extra = saved && !cards.some((c) => c.family === saved.selected) && byId.get(saved.picks[saved.selected]?.id)

    if (!extra) return join(cards)

    const siblings = versions.filter((v) => v.family === extra.family && v.kind === extra.kind)

    return join([...cards, slot(extra.family, extra, siblings)].sort((a, b) => +b.version.date - +a.version.date))

  }, [saved, versions, byId, instances, prefs?.loader])

  const pick = instances && (shelf.find((c) => c.key === saved?.selected) ?? shelf[0])

  useEffect(() => {

    if (!saved) return

    try {

      localStorage.setItem(KEY, JSON.stringify(saved))

    } catch { }

  }, [saved])

  const notify = (text: string) => {

    setToast({ text, on: true })
    clearTimeout(timer.current)

    timer.current = window.setTimeout(() => setToast({ text, on: false }), 3200)

  }

  const select = (key: string, next?: Pick) => setSaved((old) => ({ selected: key, picks: next ? { ...old?.picks, [key]: next } : { ...old?.picks } }))

  const setLoader = (loader: Loader) => pick && select(pick.family, { id: pick.id, loader })

  const choose = (v: Version) => {

    const wanted = (shelf.find((c) => c.family === v.family) ?? pick)?.loader
    const loader = wanted && v.loaders.includes(wanted) ? wanted : defaultLoader(v, prefs?.loader)

    select(v.family, { id: v.id, loader })
    setPage("Home")

  }

  const take = (i: Install) => select(i.version.family, { id: i.version.id, loader: i.loader })

  const manage = async <T,>(job: () => Promise<T>) => {

    try {

      return await job()

    } catch (e) {

      notify(String(e))

    }

  }

  const own = async (p: Slot) => p.instance ?? (await invoke<Instance>("default_instance", { game: p.id, loader: p.loader })).id

  const show = async ({ id }: Instance) => {

    await look()
    select(`#${id}`)

    return `#${id}`

  }

  const rename = (p: Slot, name: string) => manage(async () => {

    await invoke("rename_instance", { id: await own(p), name })
    await look()

  })

  const duplicate = (p: Slot) => manage(async () => {

    notify(`Duplicating ${p.name}`)

    return show(await invoke<Instance>("duplicate_instance", { id: await own(p), name: `${p.name} copy` }))

  })

  const fresh = (p: Slot) => manage(async () => show(await invoke<Instance>("create_instance", { name: `New ${usual(p.id, p.loader)}`, game: p.id, loader: p.loader })))
  const reveal = (p: Slot) => manage(async () => invoke("open_instance", { id: await own(p) }))

  const remove = (p: Slot) => manage(async () => {

    await invoke("delete_instance", { id: p.instance })
    select(p.family)
    notify(`${p.name} is in the Recycle Bin`)
    await look()

  })

  const launch = async ({ id, loader, instance }: Pick) => {

    if (run) return notify("The game is already running.")

    const tell = new Channel<Step>((step) => setRun({ id, loader, instance, ...step }))

    setRun({ id, loader, instance, stage: "Checking", percent: null })

    await invoke("launch", { game: id, loader, instance, tell }).catch((e) => notify(String(e)))

    setRun(undefined)
    look()

  }

  const win = getCurrentWindow()
  const drift = !!prefs?.motion && prefs.parallax

  const stats = <Stats instances={instances} version={pick?.version} versions={byId} />

  const library = pick && (
    <Versions
      versions={versions}
      selected={pick.id}
      onChoose={choose}
      classic={!!prefs?.classic}
      drift={drift}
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
  )

  return (
    <Preferences value={prefs}>
      <header data-tauri-drag-region>
        <div className="brand" data-tauri-drag-region>
          <Mark />
          <span>iceberg</span>
        </div>
        <nav data-tauri-drag-region>
          {PAGES.map((p) => (
            <button key={p} aria-current={page === p ? "page" : undefined} onClick={() => (p === "Browse" && page !== p && setTab("mod"), setPage(p))}>
              {p}
            </button>
          ))}
        </nav>
        <div className="controls">
          {update.ready && (
            <button className="renew" disabled={update.busy} data-hint={`Iceberg ${update.ready} is ready`} data-hint-side="bottom" onClick={update.install}>
              <span>{update.busy ? "Updating" : "Restart to update"}</span>
            </button>
          )}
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

      {pick && <Backdrop art={pick.version.art} deep={page !== "Home" || !prefs?.classic} drift={drift} />}
      <Stage page={page} warm={!!pick && [library, stats]}>
        {page === "Account" ? (
          <Profile {...self} />
        ) : page === "Settings" ? (
          machine && <Settings machine={machine} update={update} instances={instances} onChange={prefer} onReload={measure} onNotify={notify} />
        ) : page === "Stats" ? stats : pick ? (
          <>
            {page === "Home" && (
              <Home
                shelf={shelf}
                pick={pick}
                total={versions.length}
                run={run}
                classic={!!prefs?.classic}
                drift={drift}
                onSelect={select}
                onVersion={choose}
                onLoader={setLoader}
                onAll={() => setPage("Versions")}
                onLaunch={() => launch(pick)}
                onMods={() => (setTab("installed"), setPage("Browse"))}
                onRename={(name) => rename(pick, name)}
                onDuplicate={() => duplicate(pick)}
                onFresh={() => fresh(pick)}
                onFolder={() => reveal(pick)}
                onDelete={() => remove(pick)}
              />
            )}
            {page === "Versions" && library}
            {page === "Browse" && <Browse key={tab} version={pick.version} versions={versions} loader={pick.loader} instance={pick.instance} instances={instances} start={tab} classic={!!prefs?.classic} onLoader={setLoader} onChange={look} onNotify={notify} />}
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
      </Stage>
      <div className="toast" role="status" data-on={toast.on ? "" : undefined}>
        {toast.text}
      </div>
      <Hint />
    </Preferences>
  )
}