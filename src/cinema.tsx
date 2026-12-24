import { openUrl } from "@tauri-apps/plugin-opener"
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react"
import { useGlide } from "./glide"
import { Chevron, Down, External } from "./icons"
import { bundled, getBuilds, getProject, platform, search, type Found, type Hit, type Kind, type Target } from "./modrinth"
import { still } from "./still"

const TILE = 222
const PAGE = 20
const EARLY = 180
const LONG = 22
const PAUSE = 260
const LINE = 33
const HOVER = 90
const OPENER = { mod: "New worlds", resourcepack: "Popular", shader: "Popular" }

const ROWS: Record<Kind, [string, string[]][]> = {
  mod: [
    ["Popular", []],
    ["New worlds", ["worldgen"]],
    ["Prettier game", ["decoration"]],
    ["More FPS", ["optimization"]],
    ["Adventure", ["adventure"]],
    ["Mobs", ["mobs"]],
    ["Tools and armor", ["equipment"]],
    ["Storage", ["storage"]],
    ["Food", ["food"]],
    ["Magic", ["magic"]],
    ["Machines", ["technology"]],
    ["With friends", ["social"]],
    ["Handy", ["utility"]],
    ["Libraries", ["library"]],
  ],
  resourcepack: [
    ["Popular", []],
    ["Close to vanilla", ["vanilla-like"]],
    ["Realistic", ["realistic"]],
    ["Simple", ["simplistic"]],
    ["Themed", ["themed"]],
    ["Mobs", ["entities"]],
    ["Blocks", ["blocks"]],
    ["Menus", ["gui"]],
    ["Combat", ["combat"]],
    ["Sounds", ["audio"]],
    ["High resolution", ["64x", "128x", "256x", "512x+"]],
  ],
  shader: [
    ["Popular", []],
    ["Fantasy", ["fantasy"]],
    ["Realistic", ["realistic", "semi-realistic"]],
    ["Close to vanilla", ["vanilla-like"]],
    ["Atmosphere", ["atmosphere"]],
    ["For slower PCs", ["potato", "low"]],
    ["Cartoon", ["cartoon"]],
    ["Strange", ["cursed"]],
  ],
}

const VIEWS = ["About", "Gallery", "Versions"] as const

export type View = (typeof VIEWS)[number] | "Add"

type Pick = {
  hit: Hit,
  kind: Kind,
}

type Shot = {
  key: string,
  hit: Hit,
  url?: string,
  soft?: boolean,
}

const last: Partial<Record<Kind, Pick>> = {}

type Badge = (project: string) => string | false

type Props = {
  kind: Kind,
  target: Target,
  games: string[],
  query: string,
  data?: Found,
  failed: boolean,
  badge: Badge,
  onMore: () => void,
  onRetry: () => void,
  panel: (hit: Hit, kind: Kind, view: View, onView: (v?: View) => void) => React.ReactNode,
}

const compact = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 })
const picture = (h: Hit) => h.featured_gallery ?? h.gallery?.[0]
const tint = (h: Hit) => ({ "--tint": `#${(h.color ?? 0x174a86).toString(16).padStart(6, "0")}` }) as React.CSSProperties

async function load(url: string) {

  const img = new Image()

  img.fetchPriority = "high"
  img.src = url
  await img.decode()

  return url

}

function useShots(hit?: Hit) {

  const [shots, setShots] = useState<Shot[]>([])

  useEffect(() => {

    if (!hit) return

    let done = false

    const thumb = picture(hit)
    const put = (shot: Shot) => setShots((s) => (s.at(-1)?.key === shot.key ? s : [...s.filter((o) => o.key !== shot.key).slice(-2), shot]))

    if (!thumb) return put({ key: hit.project_id, hit })

    setShots((s) => (s.length ? s : [{ key: hit.project_id, hit }]))

    let rough = false

    const early = setTimeout(() => {

      load(thumb).then(() => {

        rough = true

        if (!done) put({ key: thumb, hit, url: thumb, soft: true })

      }, () => { })

    }, EARLY)

    const blank = setTimeout(() => rough || done || put({ key: hit.project_id, hit }), EARLY * 2)

    getProject(hit.project_id)
      .then(({ gallery }) => {

        const best = gallery.find((g) => g.url === thumb) ?? gallery.find((g) => g.featured) ?? gallery[0]

        return done ? "" : load(best.raw_url ?? best.url)

      })
      .then((url) => {

        if (done) return

        done = true
        clearTimeout(early)
        put({ key: url, hit, url })

      })
      .catch(() => { })

    return () => {

      done = true
      clearTimeout(early)
      clearTimeout(blank)

    }

  }, [hit])

  return { shots, settle: (key: string) => setShots((s) => (s.at(-1)?.key === key ? s.slice(-1) : s)) }

}

function Scenes({ hit }: { hit?: Hit }) {

  const { shots, settle } = useShots(hit)

  return (
    <div className="scenes" aria-hidden="true">
      <div className="reach">
        {shots.map((s) => (
          <div key={s.key} className={s.soft ? "shot soft" : "shot"} style={tint(s.hit)} onAnimationEnd={() => settle(s.key)}>
            {s.url ? <img src={s.url} alt="" /> : s.hit.icon_url && !picture(s.hit) && <img className="emblem" src={s.hit.icon_url} alt="" />}
          </div>
        ))}
      </div>
      <i />
    </div>
  )

}

type TileProps = {
  hit: Hit,
  on: boolean,
  mark: string | false,
  onPick: (h: Hit) => void,
}

function Tile({ hit, on, mark, onPick }: TileProps) {

  const wait = useRef(0)
  const art = picture(hit)

  return (
    <button
      className="tile"
      aria-pressed={on}
      style={tint(hit)}
      onPointerEnter={() => (wait.current = window.setTimeout(() => getProject(hit.project_id).catch(() => { }), HOVER))}
      onPointerLeave={() => clearTimeout(wait.current)}
      onClick={() => onPick(hit)}
    >
      {art ? <img src={art} alt="" loading="lazy" decoding="async" draggable={false} /> : hit.icon_url && <img className="emblem" src={hit.icon_url} alt="" loading="lazy" decoding="async" draggable={false} />}
      <b>{hit.title}</b>
      {mark && <mark>{mark}</mark>}
    </button>
  )

}

type RowProps = {
  name: string,
  facets: string[][],
  first: boolean,
  eager: boolean,
  picked?: string,
  badge: Badge,
  onPick: (h: Hit) => void,
  onReady: (hits: Hit[]) => void,
  onFail: () => void,
}

function Row({ name, facets, first, eager, picked, badge, onPick, onReady, onFail }: RowProps) {

  const root = useRef<HTMLElement>(null)
  const strip = useRef<HTMLDivElement>(null)
  const end = useRef<HTMLElement>(null)
  const pitch = useRef(TILE)
  const glide = useGlide(strip, pitch, false)
  const [near, setNear] = useState(eager)
  const [offset, setOffset] = useState(0)
  const [data, setData] = useState<Found>()
  const own = name === "In Iceberg already"
  const hits = data?.hits.filter((h) => own || badge(h.project_id) !== "Bundled")

  useEffect(() => {

    if (near) return

    const look = new IntersectionObserver(([e]) => e.isIntersecting && setNear(true), { root: root.current!.parentElement, rootMargin: "100% 0px" })

    look.observe(root.current!)

    return () => look.disconnect()

  }, [near])

  useEffect(() => {

    if (!near) return

    const stop = new AbortController()

    search({ facets, offset, limit: PAGE }, stop.signal).then((next) => {

      if (stop.signal.aborted) return

      setData((d) => ({ total: next.total, hits: offset && d ? [...d.hits, ...next.hits] : next.hits }))

      if (!offset) onReady(next.hits)

    }, () => {

      if (stop.signal.aborted) return
      if (first && !offset) return onFail()

      setData((d) => d && { ...d, total: d.hits.length })

    })

    return () => stop.abort()

  }, [near, offset])

  useEffect(() => {

    if (!data || data.hits.length >= data.total) return

    const more = new IntersectionObserver(([e]) => e.isIntersecting && setOffset(data.hits.length), { root: strip.current, rootMargin: "0px 900px 0px 0px" })

    more.observe(end.current!)

    return () => more.disconnect()

  }, [data])

  const edges = () => {

    const el = strip.current

    if (!el) return

    root.current!.toggleAttribute("data-back", el.scrollLeft > 4)
    root.current!.toggleAttribute("data-on", el.scrollLeft < el.scrollWidth - el.clientWidth - 4)

  }

  useLayoutEffect(edges, [data])

  const turn = (way: number) => {

    const el = strip.current!

    glide((Math.round(el.scrollLeft / TILE) + way * Math.max(1, Math.floor(el.clientWidth / TILE) - 1)) * TILE)

  }

  if (data && !hits?.length && data.hits.length >= data.total) return

  return (
    <section className="genre" ref={root} aria-label={name}>
      <h3>{name}</h3>
      <div className="lane" ref={strip} onScroll={edges}>
        {hits ? hits.map((h) => <Tile key={h.project_id} hit={h} on={h.project_id === picked} mark={!own && badge(h.project_id)} onPick={onPick} />) : Array.from({ length: 8 }, (_, i) => <i key={i} className="tile" />)}
        <i ref={end} />
      </div>
      <button className="turn" tabIndex={-1} aria-label="Back" onClick={() => turn(-1)}>
        <Chevron />
      </button>
      <button className="turn" tabIndex={-1} aria-label="Further" onClick={() => turn(1)}>
        <Chevron />
      </button>
    </section>
  )

}

function roam(e: React.KeyboardEvent<HTMLElement>) {

  const now = document.activeElement
  const [side, down] = [{ ArrowLeft: -1, ArrowRight: 1 }[e.key], { ArrowUp: -1, ArrowDown: 1 }[e.key]]

  if ((!side && !down) || !now?.matches(".tile")) return

  e.preventDefault()

  const all = [...e.currentTarget.querySelectorAll<HTMLElement>("button.tile")]
  const here = now.getBoundingClientRect()

  if (side) return (now.parentElement!.querySelectorAll<HTMLElement>("button.tile")[[...now.parentElement!.querySelectorAll("button.tile")].indexOf(now) + side])?.focus()

  const lines = all.map((el) => ({ el, box: el.getBoundingClientRect() })).filter(({ box }) => (box.top - here.top) * down! > 4)
  const top = Math.min(...lines.map(({ box }) => Math.abs(box.top - here.top)))
  const line = lines.filter(({ box }) => Math.abs(box.top - here.top) < top + 4)

  line.sort((a, b) => Math.abs(a.box.left - here.left) - Math.abs(b.box.left - here.left))[0]?.el.focus()

}

export function Cinema({ kind, target, games, query, data, failed, badge, onMore, onRetry, panel }: Props) {

  const [pick, setPick] = useState(last[kind])
  const [view, setView] = useState<View>()
  const [lost, setLost] = useState(false)
  const [attempt, setAttempt] = useState(0)
  const scope = [kind, target.game, target.loader].join()
  const asked = `${scope},${query}`
  const [was, setWas] = useState(asked)
  const opened = useRef(pick?.kind)

  if (was !== asked) {

    setWas(asked)
    setView(undefined)
    setLost(false)

  }

  useEffect(() => {

    if (!pick) return

    last[pick.kind] = pick

    const wait = setTimeout(() => getBuilds(pick.hit.project_id, games).catch(() => { }), HOVER * 3)

    return () => clearTimeout(wait)

  }, [pick])

  useEffect(() => void import("./project"), [])

  const lead = query ? data?.hits[0] : undefined

  useEffect(() => {

    if (lead) setPick({ hit: lead, kind })

  }, [lead?.project_id])

  const open = (hits: Hit[]) => {

    if (opened.current === kind) return

    opened.current = kind

    if (last[kind]) return setPick(last[kind])

    const free = hits.filter((h) => badge(h.project_id) !== "Bundled")
    const hit = free.find((h) => h.featured_gallery) ?? free[0] ?? hits[0]

    if (hit) setPick({ hit, kind })

  }

  const base = [[`project_type:${kind}`], [`versions:${target.game}`]]

  if (kind === "mod") base.push([`categories:${platform(target)}`])

  const rows = ROWS[kind].map(([name, any]): [string, string[][]] => {

    const facets = [...base]

    if (any.length) facets.push(any.map((c) => `categories:${c}`))
    if (kind === "mod" && name !== "Libraries") facets.push(["categories!=library"])

    return [name, facets]

  })

  const packed = kind === "mod" ? bundled(target) : []

  if (packed.length) rows.push(["In Iceberg already", [["project_type:mod"], packed.map((id) => `project_id:${id}`)]])

  const screen = useRef<HTMLDivElement>(null)

  useEffect(() => {

    const el = screen.current!.parentElement!

    let to = 0
    let then = 0

    const wheel = (e: WheelEvent) => {

      if (e.ctrlKey || e.shiftKey || (e.target as Element).closest(".rows, .pane, [role=menu]")) return

      const list = screen.current!.querySelector(view ? ".pane" : ".rows")

      if (!list) return

      const from = e.timeStamp - then < PAUSE ? to : list.scrollTop

      then = e.timeStamp
      to = Math.max(0, Math.min(list.scrollHeight - list.clientHeight, from + e.deltaY * (e.deltaMode ? LINE : 1)))
      list.scrollTo({ top: to, behavior: still() ? "instant" : "smooth" })

    }

    el.addEventListener("wheel", wheel, { passive: true })

    return () => el.removeEventListener("wheel", wheel)

  }, [view])

  const choose = useCallback((hit: Hit) => setPick({ hit, kind }), [kind])
  const hit = pick?.hit
  const said = hit && badge(hit.project_id)
  const trouble = query ? failed : lost

  return (
    <>
      <Scenes hit={hit} />
      <div className="screen" ref={screen} data-view={view} data-asked={query ? "" : undefined}>
        {hit && (
          <section className="bill" key={hit.project_id} aria-label={hit.title}>
            <h1 data-long={hit.title.length > LONG ? "" : undefined}>{hit.title}</h1>
            <p className="by">
              {hit.author}
              <span>
                {compact.format(hit.downloads)}
                <Down />
              </span>
              {said && <mark>{said}</mark>}
            </p>
            <p className="blurb">{hit.description}</p>
            <div className="acts">
              <button className="primary" onClick={() => setView("Add")}>
                Add to instance
              </button>
              <button className="secondary" onClick={() => openUrl(`https://modrinth.com/${pick.kind}/${hit.slug}`)}>
                Modrinth
                <External />
              </button>
              <div className="peeks" role="group" aria-label="Details">
                {VIEWS.filter((v) => v !== "Gallery" || hit.gallery?.length).map((v) => (
                  <button key={v} aria-pressed={v === view} onClick={() => setView(v === view ? undefined : v)}>
                    {v}
                  </button>
                ))}
              </div>
            </div>
          </section>
        )}
        <div className="rows" inert={!!view} onKeyDown={roam}>
          {trouble ? (
            <p className="empty">
              Couldn't reach Modrinth. <button onClick={() => (setLost(false), setAttempt(attempt + 1), onRetry())}>Try again</button>
            </p>
          ) : query ? (
            data && !data.hits.length ? (
              <p className="empty">Nothing on Modrinth matches for {target.game}.</p>
            ) : (
              <>
                <div className="found">{data?.hits.map((h) => <Tile key={h.project_id} hit={h} on={h.project_id === hit?.project_id} mark={badge(h.project_id)} onPick={choose} />)}</div>
                {data && data.hits.length < data.total && (
                  <button className="secondary more" onClick={onMore}>
                    Show more
                  </button>
                )}
              </>
            )
          ) : (
            rows.map(([name, facets], i) => <Row key={`${scope},${name},${attempt}`} name={name} facets={facets} first={!i} eager={i < 2} picked={hit?.project_id} badge={badge} onPick={choose} onReady={(hits) => name === OPENER[kind] && open(hits)} onFail={() => setLost(true)} />)
          )}
        </div>
        {hit && view && panel(hit, pick.kind, view, setView)}
      </div>
    </>
  )
}