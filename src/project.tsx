import { openUrl } from "@tauri-apps/plugin-opener"
import { useEffect, useMemo, useState } from "react"
import { Adder } from "./adder"
import type { View } from "./cinema"
import { LOADERS, type Loader, type Version } from "./catalog"
import { Arrow, Check, Close, External, LoaderIcon, Plus } from "./icons"
import { best, bundles, getBuilds, getProject, sides, spans, type Build, type Hit, type Kind, type Project as Full } from "./modrinth"
import { usePrefs } from "./prefs"
import { Prose } from "./prose"
import { still } from "./still"

type Props = {
  hit: Hit,
  kind: Kind,
  version: Version,
  versions: Version[],
  loader: Loader,
  installed: boolean,
  games: string[],
  current?: string,
  view?: View,
  onChange: () => void,
  onClose: () => void,
  onNotify: (text: string) => void,
}

const PAGE = 25
const SETTLE = 520
const count = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 })
const day = (d: string) => new Date(d).toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" })
const proper = (l: string) => (l === "optifine" ? "OptiFine" : LOADERS.find((x) => x.toLowerCase() === l) ?? l[0].toUpperCase() + l.slice(1))

export function Project({ hit, kind, version, versions, loader, installed, games, current, view, onChange, onClose, onNotify }: Props) {

  const [full, setFull] = useState<Full>()
  const [few, setFew] = useState<Build[]>()
  const [all, setAll] = useState<Build[]>()
  const [failed, setFailed] = useState(false)
  const [attempt, setAttempt] = useState(0)
  const [own, setTab] = useState<"About" | "Gallery" | "Versions">("About")
  const [adding, setAdding] = useState<Build | "any">()
  const [shown, setShown] = useState(PAGE)
  const [was, setWas] = useState(view)
  const tab = view && view !== "Add" ? view : own

  if (was !== view) {

    setWas(view)
    setAdding(undefined)

  }

  const [calm, setCalm] = useState(!view || still())

  useEffect(() => {

    const wait = setTimeout(() => setCalm(true), SETTLE)

    return () => clearTimeout(wait)

  }, [])

  const picking = !!adding || view === "Add"
  const whole = picking || tab === "Versions"

  useEffect(() => {

    let live = true

    setFailed(false)
    Promise.all([getProject(hit.project_id).then((p) => live && setFull(p)), getBuilds(hit.project_id, games).then((b) => live && setFew(b))]).catch(() => live && setFailed(true))

    return () => { live = false }

  }, [hit.project_id, attempt])

  useEffect(() => {

    if (!whole) return

    let live = true

    getBuilds(hit.project_id).then((b) => live && setAll(b), () => live && setFailed(true))

    return () => { live = false }

  }, [hit.project_id, whole, attempt])

  useEffect(() => {

    const keys = (e: KeyboardEvent) => {

      if (e.key !== "Escape" || e.defaultPrevented || document.querySelector(":popover-open, [role=menu]")) return

      if (adding) setAdding(undefined)
      else onClose()

    }

    addEventListener("keydown", keys, true)

    return () => removeEventListener("keydown", keys, true)

  }, [adding, onClose])

  const ranges = useMemo(() => (full ? spans(full.game_versions, versions) : []), [full, versions])
  const target = { game: version.id, loader }
  const betas = usePrefs()?.betas ?? true
  const known = all ?? few
  const builds = known?.filter((b) => betas || b.version_type === "release") ?? []
  const match = best(builds, kind, target)
  const comes = bundles(hit.project_id, target)
  const good = comes || installed || !!match
  const beta = known && !match && best(known, kind, target)
  const single = typeof adding === "object" && adding
  const list = single ? [single] : picking && known && builds
  const side = full && kind === "mod" && sides(full)
  const loaders = full && kind !== "resourcepack" ? full.loaders.filter((l) => l !== "minecraft") : []

  const links = full
    ? ([["Source", full.source_url], ["Issues", full.issues_url], ["Wiki", full.wiki_url], ["Discord", full.discord_url]] as const).filter(([, url]) => url?.startsWith("https://"))
    : []

  return (
    <aside className="project" aria-label={hit.title}>
      {view ? (
        <div className="crown">
          <h3>{single ? `Add ${single.version_number}` : view === "Add" ? "Add to an instance" : view}</h3>
          <button className="shut" aria-label="Close" onClick={() => (adding ? setAdding(undefined) : onClose())}>
            <Close />
          </button>
        </div>
      ) : (
        <div className="top">
          {hit.icon_url ? <img src={hit.icon_url} alt="" /> : <i />}
          <div>
            <h2>{hit.title}</h2>
            <p>
              {hit.author && `${hit.author}, `}
              {count.format(hit.downloads)} downloads
            </p>
          </div>
          <button className="shut" aria-label="Close" onClick={onClose}>
            <Close />
          </button>
        </div>
      )}
      {list ? (
        <>
          {!view && (
            <button className="back" onClick={() => setAdding(undefined)}>
              <Arrow />
              {single ? `Add ${single.version_number}` : "Add to an instance"}
            </button>
          )}
          <Adder project={hit.project_id} title={hit.title} kind={kind} builds={list} one={!!single} whole={!!all} versions={versions} target={target} current={current} onChange={onChange} onNotify={onNotify} />
        </>
      ) : (
        <>
          {!view && (
            <div className="deeds">
              <button className="primary" disabled={all && !builds.length} onClick={() => setAdding("any")}>
                Add to instance
              </button>
              <button className="secondary" onClick={() => openUrl(`https://modrinth.com/${kind}/${hit.slug}`)}>
                Modrinth
                <External />
              </button>
            </div>
          )}
          <div className="pane" key={tab}>
            {!view && (
              <div className="tabs" role="group" aria-label="Details">
                {(["About", "Gallery", "Versions"] as const)
                  .filter((t) => t !== "Gallery" || full?.gallery.length)
                  .map((t) => (
                    <button key={t} aria-pressed={t === tab} onClick={() => setTab(t)}>
                      {t}
                    </button>
                  ))}
              </div>
            )}
            {failed ? (
              <p className="empty">
                Couldn't reach Modrinth. <button onClick={() => setAttempt(attempt + 1)}>Try again</button>
              </p>
            ) : picking || (tab === "Versions" && !known?.length && !all) ? (
              <p className="lead">Loading versions</p>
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
                {calm && <Prose text={full.body} />}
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
                  {known!.slice(0, shown).map((b) => (
                    <li key={b.id}>
                      <div>
                        <b>{b.version_number}</b>
                        <small>
                          {[spans(b.game_versions, versions).join(", ") || b.game_versions.join(", "), kind !== "resourcepack" && b.loaders.map(proper).join(", "), day(b.date_published), b.version_type !== "release" && proper(b.version_type)]
                            .filter(Boolean)
                            .join(" · ")}
                        </small>
                      </div>
                      <button aria-label={`Add ${b.version_number}`} data-hint="Add this version" onClick={() => setAdding(b)}>
                        <Plus />
                      </button>
                    </li>
                  ))}
                </ul>
                {!all && <p className="lead">Loading older versions</p>}
                {all && shown < all.length && (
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