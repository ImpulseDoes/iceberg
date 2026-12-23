import { invoke } from "@tauri-apps/api/core"
import { lazy, Suspense, useCallback, useEffect, useState } from "react"
import { LOADERS, type Loader, type Version } from "./catalog"
import { Down, LoaderIcon, Search } from "./icons"
import { Menu } from "./menu"
import { bundles, chosen, platform, type Hit, type Instance, type Kind } from "./modrinth"

const TYPES: [Kind, string][] = [
  ["mod", "Mods"],
  ["resourcepack", "Resource packs"],
  ["shader", "Shaders"],
]

const compact = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 })
const PAGE = 20
const MODDED = LOADERS.slice(1)
const KEEP = 24

type Found = {
  hits: Hit[],
  total: number,
}

const seen = new Map<string, Found>()
const Project = lazy(() => import("./project").then((m) => ({ default: m.Project })))

type Props = {
  version: Version,
  versions: Version[],
  loader: Loader,
  onLoader: (l: Loader) => void,
  onNotify: (text: string) => void,
}

export function Browse({ version, versions, loader: picked, onLoader, onNotify }: Props) {

  const [type, setType] = useState<Kind>("mod")
  const [query, setQuery] = useState("")
  const [offset, setOffset] = useState(0)
  const [data, setData] = useState<Found>()
  const [failed, setFailed] = useState(false)
  const [attempt, setAttempt] = useState(0)
  const [open, setOpen] = useState<Hit>()
  const [instances, setInstances] = useState<Instance[]>([])
  const close = useCallback(() => setOpen(undefined), [])
  const loader = picked === "Vanilla" && type !== "resourcepack" ? (version.loaders[1] ?? picked) : picked
  const unsupported = type === "mod" && loader === "Vanilla"
  const target = { game: version.id, loader }
  const own = new Set(chosen(instances, target)?.content.map((c) => c.project))

  const badge = (project: string) => (bundles(project, target) ? "Bundled" : own.has(project) && "Installed")

  const look = useCallback(() => {

    invoke<Instance[]>("instances").then(setInstances, () => { })

  }, [])

  useEffect(() => {

    look()
    addEventListener("focus", look)

    return () => removeEventListener("focus", look)

  }, [look])

  useEffect(() => {

    if (unsupported) return

    const facets = [[`project_type:${type}`], [`versions:${version.id}`]]

    if (type === "mod") facets.push([`categories:${platform(loader)}`])

    const q = `${new URLSearchParams({ query, facets: JSON.stringify(facets), offset: `${offset}`, limit: `${PAGE}` })}`

    const show = ({ hits, total }: Found) => {

      setFailed(false)
      setData((d) => ({ total, hits: offset && d ? [...d.hits, ...hits] : hits }))

    }

    const known = seen.get(q)

    if (known) return show(known)

    const stop = new AbortController()

    const wait = setTimeout(
      async () => {

        try {

          const r = await fetch(`https://api.modrinth.com/v2/search?${q}`, { signal: stop.signal })

          if (!r.ok) throw new Error(`${r.status}`)

          const j = await r.json()

          seen.set(q, { hits: j.hits, total: j.total_hits })

          if (seen.size > KEEP) seen.delete(seen.keys().next().value!)

          show(seen.get(q)!)

        } catch {

          if (!stop.signal.aborted) setFailed(true)

        }

      },
      query ? 250 : 0,
    )

    return () => {

      clearTimeout(wait)
      stop.abort()

    }

  }, [type, query, offset, version.id, loader, unsupported, attempt])

  useEffect(() => {

    invoke("presence", { place: `Browsing ${TYPES.find(([t]) => t === type)![1].toLowerCase()}` }).catch(() => { })

  }, [type])

  const reset = () => {

    setOffset(0)
    setData(undefined)

  }

  return (
    <main className="browse" data-open={open ? "" : undefined}>
      <div className="bar">
        <div className="tabs" role="group" aria-label="Content type">
          {TYPES.map(([t, name]) => (
            <button key={t} aria-pressed={t === type} onClick={() => t !== type && (setType(t), reset(), close())}>
              {name}
            </button>
          ))}
        </div>
        <label className="search">
          <Search />
          <input value={query} onChange={(e) => (setQuery(e.target.value), setOffset(0))} placeholder={`Search Modrinth for ${version.id}`} spellCheck={false} />
        </label>
        {type === "mod" && !unsupported && <Menu label="Mod loader" value={loader} options={MODDED} usable={version.loaders} note={`not on ${version.id}`} onChange={(l) => (onLoader(l), reset())} glyph={(l) => <LoaderIcon name={l} />} />}
      </div>
      <div className="results">
        {unsupported ? (
          <p className="empty">No mod loader supports {version.id}.</p>
        ) : failed ? (
          <p className="empty">
            Couldn't reach Modrinth. <button onClick={() => (setFailed(false), setAttempt(attempt + 1))}>Try again</button>
          </p>
        ) : data && !data.hits.length ? (
          <p className="empty">Nothing on Modrinth matches for {version.id}.</p>
        ) : (
          <>
            <ul>
              {data?.hits.map((h) => (
                <li key={h.project_id}>
                  <button aria-pressed={h.project_id === open?.project_id} onClick={() => setOpen(h)}>
                    {h.icon_url ? <img src={h.icon_url} alt="" loading="lazy" /> : <i />}
                    <span>
                      <b>
                        {h.title}
                        {badge(h.project_id) && <mark>{badge(h.project_id)}</mark>}
                      </b>
                      <small>{h.description}</small>
                    </span>
                    <em>
                      {compact.format(h.downloads)}
                      <Down />
                    </em>
                  </button>
                </li>
              ))}
            </ul>
            {data && data.hits.length < data.total && (
              <button className="secondary more" onClick={() => setOffset(data.hits.length)}>
                Show more
              </button>
            )}
          </>
        )}
      </div>
      <Suspense>{open && <Project key={open.project_id} hit={open} kind={type} version={version} versions={versions} loader={loader} installed={own.has(open.project_id)} onChange={look} onClose={close} onNotify={onNotify} />}</Suspense>
    </main>
  )
}