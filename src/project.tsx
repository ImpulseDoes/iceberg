import { openUrl } from "@tauri-apps/plugin-opener"
import { useEffect, useMemo, useState } from "react"
import { Adder } from "./adder"
import { LOADERS, type Loader, type Version } from "./catalog"
import { Arrow, Check, Close, External, LoaderIcon, Plus } from "./icons"
import { best, bundles, get, getBuilds, sides, spans, type Build, type Hit, type Kind, type Project as Full } from "./modrinth"
import { usePrefs } from "./prefs"
import { Prose } from "./prose"

type Props = {
  hit: Hit,
  kind: Kind,
  version: Version,
  versions: Version[],
  loader: Loader,
  installed: boolean,
  current?: string,
  onChange: () => void,
  onClose: () => void,
  onNotify: (text: string) => void,
}

const PAGE = 25
const count = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 })
const day = (d: string) => new Date(d).toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" })
const proper = (l: string) => (l === "optifine" ? "OptiFine" : LOADERS.find((x) => x.toLowerCase() === l) ?? l[0].toUpperCase() + l.slice(1))

export function Project({ hit, kind, version, versions, loader, installed, current, onChange, onClose, onNotify }: Props) {

  const [data, setData] = useState<{ full: Full, builds: Build[] }>()
  const [failed, setFailed] = useState(false)
  const [attempt, setAttempt] = useState(0)
  const [tab, setTab] = useState<"About" | "Gallery" | "Versions">("About")
  const [adding, setAdding] = useState<Build[]>()
  const [shown, setShown] = useState(PAGE)

  useEffect(() => {

    const stop = new AbortController()

    setFailed(false)
    Promise.all([get<Full>(`/project/${hit.project_id}`, stop.signal), getBuilds(hit.project_id, stop.signal)])
      .then(([full, builds]) => setData({ full, builds }))
      .catch(() => !stop.signal.aborted && setFailed(true))

    return () => stop.abort()

  }, [hit.project_id, attempt])

  useEffect(() => {

    const keys = (e: KeyboardEvent) => {

      if (e.key !== "Escape" || e.defaultPrevented || document.querySelector(":popover-open, [role=menu]")) return

      if (adding) setAdding(undefined)
      else onClose()

    }

    addEventListener("keydown", keys, true)

    return () => removeEventListener("keydown", keys, true)

  }, [adding, onClose])

  const ranges = useMemo(() => (data ? spans(data.full.game_versions, versions) : []), [data, versions])
  const target = { game: version.id, loader }
  const betas = usePrefs()?.betas ?? true
  const builds = data?.builds.filter((b) => betas || b.version_type === "release") ?? []
  const match = best(builds, kind, target)
  const comes = bundles(hit.project_id, target)
  const good = comes || installed || !!match
  const beta = data && !match && best(data.builds, kind, target)
  const full = data?.full
  const side = full && kind === "mod" && sides(full)
  const loaders = full && kind !== "resourcepack" ? full.loaders.filter((l) => l !== "minecraft") : []

  const links = full
    ? ([["Source", full.source_url], ["Issues", full.issues_url], ["Wiki", full.wiki_url], ["Discord", full.discord_url]] as const).filter(([, url]) => url?.startsWith("https://"))
    : []

  return (
    <aside className="project" aria-label={hit.title}>
      <div className="top">
        {hit.icon_url ? <img src={hit.icon_url} alt="" /> : <i />}
        <div>
          <h2>{hit.title}</h2>
          <p>
            {hit.author}, {count.format(hit.downloads)} downloads
          </p>
        </div>
        <button className="shut" aria-label="Close" onClick={onClose}>
          <Close />
        </button>
      </div>
      {adding ? (
        <>
          <button className="back" onClick={() => setAdding(undefined)}>
            <Arrow />
            {adding.length === 1 ? `Add ${adding[0].version_number}` : "Add to an instance"}
          </button>
          <Adder project={hit.project_id} title={hit.title} kind={kind} builds={adding} versions={versions} target={target} current={current} onChange={onChange} onNotify={onNotify} />
        </>
      ) : (
        <>
          <div className="deeds">
            <button className="primary" disabled={!builds.length} onClick={() => setAdding(builds)}>
              Add to instance
            </button>
            <button className="secondary" onClick={() => openUrl(`https://modrinth.com/${kind}/${hit.slug}`)}>
              Modrinth
              <External />
            </button>
          </div>
          <div className="pane" key={tab}>
            <div className="tabs" role="group" aria-label="Details">
              {(["About", "Gallery", "Versions"] as const)
                .filter((t) => t !== "Gallery" || full?.gallery.length)
                .map((t) => (
                  <button key={t} aria-pressed={t === tab} onClick={() => setTab(t)}>
                    {t}
                  </button>
                ))}
            </div>
            {failed ? (
              <p className="empty">
                Couldn't reach Modrinth. <button onClick={() => setAttempt(attempt + 1)}>Try again</button>
              </p>
            ) : !full ? (
              <p className="lead">{hit.description}</p>
            ) : tab === "About" ? (
              <>
                <p className="lead">{hit.description}</p>
                <dl>
                  <dt>Your pick</dt>
                  <dd className={good ? "good" : "bad"}>
                    {good && <Check />}
                    {comes ? "Bundled with" : installed ? "Installed in" : match ? "Works on" : beta ? "Only a beta for" : "No version for"} {version.id} {loader}
                  </dd>
                  {loaders.length > 0 && (
                    <>
                      <dt>{kind === "shader" ? "Runs on" : "Loaders"}</dt>
                      <dd>
                        {loaders.map((l) => (
                          <span key={l}>
                            {LOADERS.some((x) => x.toLowerCase() === l) && <LoaderIcon name={proper(l)} />}
                            {proper(l)}
                          </span>
                        ))}
                      </dd>
                    </>
                  )}
                  {ranges.length > 0 && (
                    <>
                      <dt>Minecraft</dt>
                      <dd>{ranges.join(", ")}</dd>
                    </>
                  )}
                  {side && (
                    <>
                      <dt>Side</dt>
                      <dd>{side}</dd>
                    </>
                  )}
                  <dt>Updated</dt>
                  <dd>{day(full.updated)}</dd>
                  {full.license?.id && (
                    <>
                      <dt>License</dt>
                      <dd>{full.license.id.replace(/^LicenseRef-/, "").replaceAll("-", " ")}</dd>
                    </>
                  )}
                  {links.length > 0 && (
                    <>
                      <dt>Links</dt>
                      <dd>
                        {links.map(([name, url]) => (
                          <button key={name} onClick={() => openUrl(url!)}>
                            {name}
                          </button>
                        ))}
                      </dd>
                    </>
                  )}
                </dl>
                <Prose text={full.body} />
              </>
            ) : tab === "Gallery" ? (
              <div className="gallery">
                {full.gallery.map((g) => (
                  <figure key={g.url}>
                    <img src={g.url} alt={g.title ?? ""} loading="lazy" />
                    {g.title && <figcaption>{g.title}</figcaption>}
                  </figure>
                ))}
              </div>
            ) : (
              <>
                <ul className="builds">
                  {data.builds.slice(0, shown).map((b) => (
                    <li key={b.id}>
                      <div>
                        <b>{b.version_number}</b>
                        <small>
                          {[spans(b.game_versions, versions).join(", ") || b.game_versions.join(", "), kind !== "resourcepack" && b.loaders.map(proper).join(", "), day(b.date_published), b.version_type !== "release" && proper(b.version_type)]
                            .filter(Boolean)
                            .join(" · ")}
                        </small>
                      </div>
                      <button aria-label={`Add ${b.version_number}`} data-hint="Add this version" onClick={() => setAdding([b])}>
                        <Plus />
                      </button>
                    </li>
                  ))}
                </ul>
                {shown < data.builds.length && (
                  <button className="secondary more" onClick={() => setShown(shown + PAGE)}>
                    Show more
                  </button>
                )}
              </>
            )}
          </div>
        </>
      )}
    </aside>
  )
}