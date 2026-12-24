import { invoke } from "@tauri-apps/api/core"
import { lazy, Suspense, useCallback, useEffect, useState } from "react"
import { Cinema, type View } from "./cinema"
import { LOADERS, usual, type Loader, type Version } from "./catalog"
import { Down, LoaderIcon, Search } from "./icons"
import { Menu } from "./menu"
import { Mine } from "./mine"
import { bundles, chosen, platform, search, type Found, type Hit, type Instance, type Kind } from "./modrinth"

const TYPES: [Kind, string][] = [
  ["mod", "Mods"],
  ["resourcepack", "Resource packs"],
  ["shader", "Shaders"],
]

export type Tab = Kind | "installed"

const compact = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 })
const PAGE = 20
const MODDED = LOADERS.slice(1)

const Project = lazy(() => import("./project").then((m) => ({ default: m.Project })))

type Props = {
  version: Version,
  versions: Version[],
  loader: Loader,
  instance?: string,
  instances: Instance[],
  start: Tab,
  classic: boolean,
  onLoader: (l: Loader) => void,
  onChange: () => Promise<void>,
  onNotify: (text: string) => void,
}

export function Browse({ version, versions, loader: picked, instance, instances, start, classic, onLoader, onChange, onNotify }: Props) {

  const [type, setType] = useState(start)
  const [query, setQuery] = useState("")
  const [offset, setOffset] = useState(0)
  const [data, setData] = useState<Found>()
  const [failed, setFailed] = useState(false)
  const [attempt, setAttempt] = useState(0)
  const [open, setOpen] = useState<{ hit: Hit, kind: Kind }>()
  const close = useCallback(() => setOpen(undefined), [])
  const listing = type === "installed"
  const loader = picked === "Vanilla" && type !== "resourcepack" && !listing ? (version.loaders[1] ?? picked) : picked
  const unsupported = type === "mod" && loader === "Vanilla"
  const rows = !classic && !query.trim()
  const target = { game: version.id, loader }
  const mine = chosen(instances, target, instance)
  const own = new Set(mine?.content.map((c) => c.project))

  const games = [...new Set([version.id, ...instances.map((i) => i.game)])]

  const badge = (project: string) => (bundles(project, target) ? "Bundled" : own.has(project) && "Installed")

  useEffect(() => {

    if (unsupported || listing || rows) return

    const facets = [[`project_type:${type}`], [`versions:${version.id}`]]

    if (type === "mod") facets.push([`categories:${platform(target)}`])

    const show = ({ hits, total }: Found) => {

      setFailed(false)
      setData((d) => ({ total, hits: offset && d ? [...d.hits, ...hits] : hits }))

    }

    const stop = new AbortController()

    const wait = setTimeout(
      async () => {

        try {

          const found = await search({ query, facets, offset, limit: PAGE }, stop.signal)

          if (!stop.signal.aborted) show(found)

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

  }, [type, query, offset, version.id, loader, unsupported, listing, rows, attempt])

  useEffect(() => {

    invoke("presence", { place: listing ? "Managing mods" : `Browsing ${TYPES.find(([t]) => t === type)![1].toLowerCase()}` }).catch(() => { })

  }, [type, listing])

  const reset = () => {

    setOffset(0)
    setData(undefined)

  }

  const project = (hit: Hit, kind: Kind, onClose: () => void, view?: View) => (
    <Project key={hit.project_id} hit={hit} kind={kind} version={version} versions={versions} loader={loader} installed={own.has(hit.project_id)} games={games} current={mine?.id} onChange={onChange} onClose={onClose} onNotify={onNotify} view={view} />
  )

  const cinema = !classic && !listing && !unsupported

  return (
    <main className={classic ? "browse" : "browse wide"} data-open={open && !cinema ? "" : undefined}>
      <div className="bar">
        <div className="tabs" role="group" aria-label="Content type">
          {TYPES.map(([t, name]) => (
            <button key={t} aria-pressed={t === type} onClick={() => t !== type && (listing && setQuery(""), setType(t), reset(), close())}>
              {name}
            </button>
          ))}
          <button aria-pressed={listing} onClick={() => !listing && (setType("installed"), setQuery(""), close())}>
            Installed
            {!!mine?.content.length && <small>{mine.content.length}</small>}
          </button>
        </div>
        <label className="search">
          <Search />
          <input value={query} onChange={(e) => (setQuery(e.target.value), setOffset(0))} placeholder={listing ? `Search in ${mine?.name ?? usual(version.id, loader)}` : `Search Modrinth for ${version.id}`} spellCheck={false} />
        </label>
        {type === "mod" && !unsupported && !instance && <Menu label="Mod loader" value={loader} options={MODDED} usable={version.loaders} note={`not on ${version.id}`} onChange={(l) => (onLoader(l), reset())} glyph={(l) => <LoaderIcon name={l} />} />}
      </div>
      {cinema ? (
        <Cinema
          kind={type}
          target={target}
          games={games}
          query={query.trim()}
          data={data}
          failed={failed}
          badge={badge}
          onMore={() => setOffset(data!.hits.length)}
          onRetry={() => (setFailed(false), setAttempt(attempt + 1))}
          panel={(hit, kind, view, onView) => <Suspense>{project(hit, kind, () => onView(), view)}</Suspense>}
        />
      ) : (
        <>
          <div className="results">
            {listing ? (
              <Mine key={mine?.id} instance={mine} query={query} opened={open?.hit.project_id} onOpen={(hit, kind) => setOpen({ hit, kind })} onChange={onChange} onNotify={onNotify} />
            ) : unsupported ? (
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
                      <button aria-pressed={h.project_id === open?.hit.project_id} onClick={() => setOpen({ hit: h, kind: type })}>
                        {h.icon_url ? <img src={h.icon_url} alt="" loading="lazy" decoding="async" /> : <i />}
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
          <Suspense>{open && project(open.hit, open.kind, close)}</Suspense>
        </>
      )}
    </main>
  )
}