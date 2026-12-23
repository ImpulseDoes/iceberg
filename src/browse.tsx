import { useCallback, useEffect, useState } from "react"
import type { Loader, Version } from "./catalog"
import { Down, LoaderIcon, Search } from "./icons"
import { Menu } from "./menu"
import type { Hit, Kind } from "./modrinth"
import { Project } from "./project"

const TYPES: [Kind, string][] = [
  ["mod", "Mods"],
  ["resourcepack", "Resource packs"],
  ["shader", "Shaders"],
]

const compact = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 })
const PAGE = 20

type Props = {
  version: Version,
  versions: Version[],
  loader: Loader,
  onLoader: (l: Loader) => void,
  onNotify: (text: string) => void,
}

export function Browse({ version, versions, loader, onLoader, onNotify }: Props) {

  const [type, setType] = useState<Kind>("mod")
  const [query, setQuery] = useState("")
  const [offset, setOffset] = useState(0)
  const [data, setData] = useState<{ hits: Hit[], total: number }>()
  const [failed, setFailed] = useState(false)
  const [attempt, setAttempt] = useState(0)
  const [open, setOpen] = useState<Hit>()
  const close = useCallback(() => setOpen(undefined), [])
  const needsLoader = type === "mod" && loader === "Vanilla"

  useEffect(() => {

    if (needsLoader) return

    const stop = new AbortController()

    const wait = setTimeout(
      async () => {

        const facets = [[`project_type:${type}`], [`versions:${version.id}`]]

        if (type === "mod") facets.push([`categories:${loader.toLowerCase()}`])

        const q = new URLSearchParams({ query, facets: JSON.stringify(facets), offset: `${offset}`, limit: `${PAGE}` })

        try {

          const r = await fetch(`https://api.modrinth.com/v2/search?${q}`, { signal: stop.signal })

          if (!r.ok) throw new Error(`${r.status}`)

          const j = await r.json()

          setFailed(false)
          setData((d) => ({ total: j.total_hits, hits: offset && d ? [...d.hits, ...j.hits] : j.hits }))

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

  }, [type, query, offset, version.id, loader, needsLoader, attempt])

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
        {type === "mod" && <Menu label="Mod loader" value={loader} options={version.loaders} onChange={(l) => (onLoader(l), reset())} glyph={(l) => <LoaderIcon name={l} />} />}
      </div>
      <div className="results">
        {needsLoader ? (
          <p className="empty">
            {version.loaders.length > 1 ? "Mods need a loader. Pick one in the top right." : `No mod loader supports ${version.id}.`}
          </p>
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
                      <b>{h.title}</b>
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
      {open && <Project key={open.project_id} hit={open} kind={type} version={version} versions={versions} loader={loader} onClose={close} onNotify={onNotify} />}
    </main>
  )
}