import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react"
import { Backdrop } from "./backdrop"
import type { Art, Family, Loader, Version } from "./catalog"
import { Arrow, LoaderIcon } from "./icons"
import type { Install, Shelf } from "./installed"
import { Menu } from "./menu"
import { Play } from "./play"
import { Rail } from "./rail"
import { still } from "./still"
import { Tags } from "./tags"

const SIZES = [92, 38, 33, 29, 26, 23, 21, 19, 18]
const LINE = 1.42
const TITLE = 118
const FADE = 130
const ABOVE = 4
const NEEDS = 480
const SMOOTH = 0.12
const REST = 120
const PAUSE = 140
const NOTCH = 100

type Props = {
  families: Family[],
  aim: number,
  scope: string,
  selected: string,
  shelf: Shelf,
  drift: boolean,
  onChoose: (v: Version) => void,
}

type Spot = {
  y: number,
  size: number,
  opacity: number,
}

const day = (d: Date) => d.toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" })
const size = (away: number) => SIZES[Math.min(away, SIZES.length - 1)]
const mix = (a: number, b: number, t: number) => a + (b - a) * t
const clamp = (n: number, low = 0, high = 1) => Math.max(low, Math.min(high, n))

function run(count: number) {

  let sum = 0

  for (let away = 1; away <= count; away++) sum += size(away) * LINE

  return sum

}

function spot(i: number, at: number, above: number, tall: number): Spot {

  const away = Math.abs(i - at)
  const up = Math.min(at, above)
  const top = run(up)
  const opacity = away ? Math.max(0.38, 1 - away * 0.09) : 1

  if (i > at) return { y: top + TITLE + tall + run(away - 1), size: size(away), opacity }

  return { y: top - run(away), size: size(away), opacity: away > up ? 0 : opacity }

}

function usePicture(next?: Art) {

  const [art, setArt] = useState(next)

  useEffect(() => {

    if (next?.url === art?.url) return

    let stop = false

    const wait = setTimeout(async () => {

      if (next) {

        const img = new Image()

        img.src = next.url
        await img.decode().catch(() => { })

      }

      if (!stop) setArt(next)

    }, PAUSE)

    return () => {

      stop = true
      clearTimeout(wait)

    }

  }, [next, art])

  return art

}

export function Dive({ families, aim, scope, selected, shelf, drift, onChoose }: Props) {

  const root = useRef<HTMLDivElement>(null)
  const list = useRef<HTMLDivElement>(null)
  const info = useRef<HTMLElement>(null)
  const s = useRef({ pos: aim, want: aim, target: aim, tall: 0, then: 0, frame: 0, rest: 0, near: aim, widths: [] as number[] }).current
  const [at, setAt] = useState(aim)
  const [was, setWas] = useState(scope)
  const [picked, setPicked] = useState<Record<string, string>>({})
  const [peek, setPeek] = useState<Version>()
  const last = families.length - 1

  if (was !== scope) {

    setWas(scope)
    setAt(aim)
    setPeek(undefined)

  }

  const shown = useMemo(() => families.map((f) => {

    const find = (id?: string) => f.versions.find((v) => v.id === id)
    const own = shelf.installs.filter((i) => i.version.family === f.name && find(i.version.id))
    const version = find(picked[f.name]) ?? find(selected) ?? own.find((i) => i.version.id === shelf.picks[f.name]?.id)?.version ?? own[0]?.version ?? f.versions[0]

    return { family: f, version, own }

  }), [families, picked, selected, shelf.installs, shelf.picks])

  const paint = useCallback(() => {

    if (!info.current) return

    const el = list.current!
    const room = el.clientHeight
    const above = clamp(Math.floor((room - NEEDS) / 45) + 1, 0, ABOVE)
    const low = Math.floor(s.pos)
    const high = Math.min(low + 1, el.children.length - 1)
    const t = s.pos - low

    for (let i = 0; i < el.children.length; i++) {

      const row = el.children[i] as HTMLElement
      const a = spot(i, low, above, s.tall)
      const b = spot(i, high, above, s.tall)
      const y = mix(a.y, b.y, t)
      const focus = clamp(1 - Math.abs(i - s.pos))
      const fit = mix(1, Math.min(1, (root.current!.clientWidth - 200) / (s.widths[i] || 1)), focus)
      const scale = (mix(a.size, b.size, t) * fit) / SIZES[0]
      const opacity = mix(a.opacity, b.opacity, t) * (focus ? 1 : clamp((room - y) / FADE))

      row.style.visibility = opacity > 0.01 ? "" : "hidden"

      if (opacity <= 0.01) continue

      row.style.opacity = opacity.toFixed(3)
      row.style.transform = `translateY(${y.toFixed(2)}px) scale(${scale.toFixed(4)})`
      row.style.setProperty("--s", scale.toFixed(4))
      row.style.setProperty("--focus", focus.toFixed(3))

      if (i === s.near) {

        const clear = clamp(1 - 2.4 * Math.abs(i - s.pos))

        info.current.style.transform = `translateY(${(y + TITLE * scale).toFixed(2)}px)`
        info.current.style.opacity = clear.toFixed(3)
        info.current.style.pointerEvents = clear > 0.5 ? "" : "none"

      }

    }

  }, [s])

  const kick = useCallback((instant = false) => {

    const step = (now: number) => {

      if (!info.current) return void (s.frame = 0)

      const part = 1 - Math.exp(-Math.min(0.05, (now - s.then) / 1000) / SMOOTH)
      const tall = info.current.offsetHeight

      s.then = now
      s.pos += (s.target - s.pos) * part
      s.tall += (tall - s.tall) * Math.min(1, part * 1.6)

      const done = Math.abs(s.target - s.pos) < 0.0015 && Math.abs(tall - s.tall) < 0.4

      if (done) [s.pos, s.tall] = [s.target, tall]

      const near = Math.round(s.pos)

      if (near !== s.near) {

        s.near = near
        setAt(near)
        setPeek(undefined)

      }

      paint()
      s.frame = done && s.target === Math.round(s.target) ? 0 : requestAnimationFrame(step)

    }

    if (instant || still()) {

      cancelAnimationFrame(s.frame)
      s.frame = 0
      s.pos = s.want = s.target = Math.round(s.target)
      s.tall = info.current?.offsetHeight ?? 0

      if (s.near !== s.pos) {

        s.near = s.pos
        setAt(s.pos)
        setPeek(undefined)

      }

      return paint()

    }

    if (s.frame) return

    s.then = performance.now()
    s.frame = requestAnimationFrame(step)

  }, [s, paint])

  const go = useCallback((to: number) => {

    clearTimeout(s.rest)
    s.want = s.target = clamp(Math.round(to), 0, last)
    kick()

  }, [s, last, kick])

  useLayoutEffect(() => {

    s.pos = s.want = s.target = s.near = clamp(aim, 0, Math.max(0, last))

  }, [scope])

  useLayoutEffect(() => {

    if (last < 0) return

    s.widths = [...list.current!.children].map((row) => (row.firstElementChild as HTMLElement).offsetWidth)

    if (s.target > last) s.target = last

    if (!s.frame) kick(true)

  }, [shown, scope])

  useEffect(() => {

    if (last < 0) return

    const resize = new ResizeObserver(() => kick())

    resize.observe(info.current!)
    resize.observe(list.current!)

    return () => resize.disconnect()

  }, [last < 0, kick])

  useEffect(() => () => {

    cancelAnimationFrame(s.frame)
    clearTimeout(s.rest)
    s.frame = 0

  }, [s])

  useEffect(() => {

    const steps: Record<string, number> = { ArrowDown: 1, ArrowUp: -1, PageDown: 4, PageUp: -4, Home: -Infinity, End: Infinity }

    const keys = (e: KeyboardEvent) => {

      const on = document.activeElement
      const typing = on instanceof HTMLInputElement && (e.key === "Home" || e.key === "End")

      if (!steps[e.key] || typing || e.defaultPrevented || e.ctrlKey || e.altKey || e.shiftKey || root.current!.closest("[inert]") || on?.closest("[role=menu]")) return

      e.preventDefault()
      go(clamp(s.target + steps[e.key], 0, Math.max(0, last)))

    }

    addEventListener("keydown", keys)

    return () => removeEventListener("keydown", keys)

  }, [s, go, last])

  const wheel = (e: React.WheelEvent) => {

    const chips = (e.target as Element).closest(".chips")

    if (last < 0 || (e.target as Element).closest("[role=menu]") || (chips && chips.scrollHeight > chips.clientHeight + 1)) return

    s.want = s.target = clamp(s.want + e.deltaY / NOTCH, 0, last)
    clearTimeout(s.rest)
    s.rest = window.setTimeout(() => go(s.want), REST)
    kick()

  }

  const now = shown[Math.min(at, last)]
  const mine = now?.own.filter((i) => i.version === now.version) ?? []
  const [loader, setLoader] = useState<Loader>()
  const one = mine.find((i) => i.loader === loader) ?? mine.find((i) => i.loader === shelf.picks[now.family.name]?.loader) ?? mine[0]
  const owned = useMemo(() => new Map(now?.own.toReversed().map((i: Install) => [i.version.id, i.loader])), [now?.own])
  const years = useMemo(() => [...new Set(families.map((f) => f.versions[0].date.getFullYear()))], [families])
  const picture = usePicture((peek ?? now?.version)?.art)
  const column = 24 + Math.max(0, ...families.map((f) => f.name.length)) * 19

  const rows = useMemo(() => shown.map(({ family, version, own }, i) => {

    const tail = version.id.startsWith(family.name) ? version.id.slice(family.name.length) : undefined

    return (
      <button key={family.name} tabIndex={-1} aria-label={family.name} onMouseDown={(e) => e.preventDefault()} onClick={() => go(i)}>
        <b>
          {tail === undefined ? <u>{family.name}</u> : family.name}
          <i data-over={tail === undefined ? "" : undefined}>{tail ?? version.id}</i>
        </b>
        <span>
          {family.drop ?? family.versions[0].date.getFullYear()}
          {own[0] && <LoaderIcon name={own[0].loader} />}
        </span>
      </button>
    )

  }), [shown, go])

  return (
    <>
      <Backdrop art={picture} deep={false} drift={drift} />
      <div className="murk" style={{ opacity: last > 0 ? (0.36 * at) / last : 0 }} />
      <div className="well" ref={root} onWheel={wheel}>
        <div className="rungs" ref={list} style={{ "--column": `${column}px` } as React.CSSProperties}>
          {rows}
        </div>
        {now && (
          <section className="info" ref={info} aria-label={now.version.id}>
            <p className="when">
              {peek ? `${peek.id}, ${day(peek.date)}` : [now.version.drop, day(now.version.date)].filter(Boolean).join(", ")}
              {one && !peek && (
                <>
                  <LoaderIcon name={one.loader} />
                  {one.loader}
                </>
              )}
            </p>
            {now.version.about && <p className="tale">{now.version.about}</p>}
            <Tags key={now.family.name} family={now.family} selected={now.version.id} owned={owned} onPeek={setPeek} onChoose={(v) => setPicked((old) => ({ ...old, [now.family.name]: v.id }))} />
            <div className="actions">
              {one && <Play pick={{ id: one.version.id, loader: one.loader }} run={shelf.run} onLaunch={() => shelf.onLaunch(one)} />}
              <button className={one ? "secondary" : "primary"} onClick={() => (one ? shelf.onView(one) : onChoose(now.version))}>
                View
                <Arrow />
              </button>
              {mine.length > 1 && <Menu label="Installed loader" value={one!.loader} options={mine.map((i) => i.loader)} onChange={setLoader} glyph={(l) => <LoaderIcon name={l} />} />}
            </div>
          </section>
        )}
        {years.length > 1 && now && <Rail steady years={years} current={now.family.versions[0].date.getFullYear()} onJump={(y) => go(families.findIndex((f) => f.versions[0].date.getFullYear() === y))} />}
      </div>
    </>
  )
}