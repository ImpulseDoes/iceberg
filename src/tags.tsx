import { useLayoutEffect, useRef, useState } from "react"
import { DROPS, type Family, type Loader, type Version } from "./catalog"
import { Chevron, LoaderIcon } from "./icons"
import { still } from "./still"

type Props = {
  family: Family,
  selected: string,
  owned?: Map<string, Loader>,
  onPeek: (v?: Version) => void,
  onChoose: (v: Version) => void,
}

type Spot = {
  x: number,
  y: number,
  opacity: string,
}

const MOST = 4
const EASE = "cubic-bezier(0.2, 0.7, 0.2, 1)"
const TIME = 300

function measure(el: HTMLElement) {

  const { left, top, height } = el.getBoundingClientRect()
  const zoom = el.currentCSSZoom

  const spots = new Map([...el.children].map((c): [Element, Spot] => {

    const r = c.getBoundingClientRect()

    return [c, { x: (r.left - left) / zoom, y: (r.top - top) / zoom, opacity: getComputedStyle(c).opacity }]

  }))

  return { height: height / zoom, spots }

}

export function Tags({ family, selected, owned, onPeek, onChoose }: Props) {

  const root = useRef<HTMLDivElement>(null)
  const before = useRef<ReturnType<typeof measure>>(undefined)
  const moves = useRef<Animation[]>([])
  const [open, setOpen] = useState(false)
  const [closing, setClosing] = useState(false)
  const { versions } = family
  const extra = versions.length - MOST
  const short = new Set([...new Set([...versions.filter((v) => v.id === selected), ...versions.filter((v) => owned?.has(v.id)), ...versions])].slice(0, MOST))
  const brief = (i: number) => extra <= 0 || short.has(versions[i])

  const toggle = () => {

    before.current = measure(root.current!)

    setClosing(open)
    setOpen(!open)

  }

  useLayoutEffect(() => {

    const was = before.current
    const el = root.current!

    if (!was) return

    before.current = undefined

    for (const move of moves.current) move.cancel()

    moves.current = []

    if (still()) return setClosing(false)

    const leaving = new Set(open ? [] : el.querySelectorAll<HTMLElement>("[data-extra]"))

    for (const c of el.children as HTMLCollectionOf<HTMLElement>) {

      const spot = leaving.has(c) && was.spots.get(c)

      c.style.cssText = spot ? `position: absolute; left: ${spot.x}px; top: ${spot.y}px; pointer-events: none` : ""

    }

    const now = measure(el)
    const grow = el.animate([{ height: `${was.height}px`, overflow: "clip" }, { height: `${now.height}px`, overflow: "clip" }], { duration: TIME, easing: EASE })

    grow.onfinish = () => setClosing(false)
    moves.current.push(grow)

    let fresh = 0

    for (const [c, to] of now.spots) {

      const from = was.spots.get(c)

      if (leaving.has(c as HTMLElement)) {

        moves.current.push(c.animate([{ opacity: from?.opacity ?? 1 }, { opacity: 0 }], { duration: TIME / 2, easing: "ease-out", fill: "forwards" }))

      } else if (from) {

        moves.current.push(c.animate([{ transform: `translate(${from.x - to.x}px, ${from.y - to.y}px)`, opacity: from.opacity }, { transform: "none", opacity: 1 }], { duration: TIME, easing: EASE }))

      } else {

        const delay = Math.min(fresh++ * 18, 200)

        moves.current.push(c.animate([{ transform: "translateY(-8px)", opacity: 0 }, { transform: "none", opacity: 1 }], { duration: 220, delay, easing: EASE, fill: "backwards" }))

      }

    }

  }, [open])

  return (
    <div className="chips" ref={root} onPointerLeave={() => onPeek()}>
      {versions.map((v, i) => (open || closing || brief(i)) && (
        <button
          key={v.id}
          data-extra={brief(i) ? undefined : ""}
          aria-pressed={v.id === selected}
          onPointerEnter={() => onPeek(v)}
          onFocus={() => onPeek(v)}
          onBlur={() => onPeek()}
          onClick={() => onChoose(v)}
        >
          {owned?.has(v.id) && <LoaderIcon name={owned.get(v.id)!} />}
          {v.id}
          {v.kind === "release" && DROPS[v.id] && DROPS[v.id] !== family.drop && <small>{DROPS[v.id]}</small>}
        </button>
      ))}
      {extra > 0 && (
        <button className="rest" aria-expanded={open} aria-label={open ? "Show fewer versions" : `Show ${extra} more versions`} data-hint={open ? "Show fewer" : `${extra} more`} onClick={toggle}>
          <Chevron />
        </button>
      )}
    </div>
  )
}