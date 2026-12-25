import { useLayoutEffect, useRef, useState } from "react"
import { usual } from "./catalog"
import { useDrift } from "./drift"
import { useGlide } from "./glide"
import type { Slot } from "./home"
import { Blocks, LoaderIcon, Mark } from "./icons"

const FLOE = 100
const ALL = 92
const SHARE = 0.62
const LEAST = 410

type Props = {
  shelf: Slot[],
  selected: string,
  total: number,
  drift: boolean,
  onSelect: (key: string) => void,
  onAll: () => void,
  children: React.ReactNode,
}

function measure(width: number, count: number) {

  const room = Math.max(3, Math.floor((width - ALL) / FLOE))
  const pitch = Math.floor((width - ALL) / room)
  const wide = Math.min(room - 1, Math.max(Math.round(room * SHARE), Math.ceil(LEAST / pitch)))

  return { room, pitch, wide: Math.max(wide, room - count + 1) }

}

export function Columns({ shelf, selected, total, drift, onSelect, onAll, children }: Props) {

  const root = useRef<HTMLElement>(null)
  const strip = useRef<HTMLDivElement>(null)
  const art = useRef<HTMLDivElement>(null)
  const pitch = useRef(FLOE)
  const known = useRef(0)
  const [width, setWidth] = useState(0)
  const glide = useGlide(strip, pitch)
  const size = measure(width, shelf.length)
  const moved = useRef(selected)
  const at = Math.max(0, shelf.findIndex((p) => p.key === selected))
  const behind = shelf[at]?.version.art

  pitch.current = size.pitch

  if (moved.current !== selected) moved.current = ""

  useDrift(art, drift)

  useLayoutEffect(() => {

    const el = root.current!
    const look = () => setWidth(el.clientWidth)
    const resize = new ResizeObserver(look)

    look()
    resize.observe(el)

    return () => resize.disconnect()

  }, [])

  useLayoutEffect(() => {

    if (!width) return

    const now = strip.current!.scrollLeft / size.pitch
    const low = at + size.wide + 1 - size.room
    const high = at - 1

    glide(Math.max(low, Math.min(high, Math.round(now))) * size.pitch, known.current !== width)
    known.current = width

  }, [at, width, size.pitch, size.wide, size.room, glide])

  return (
    <main className="home columns" ref={root} style={{ "--pitch": `${size.pitch}px`, "--wide": size.wide, "--room": size.room, "--at": at } as React.CSSProperties}>
      <div className="floes" ref={strip}>
        {width > 0 && (
          <div className="track">
            {shelf.map((p, i) => (
              <button key={p.key} className="floe" data-on={p.key === selected ? "" : undefined} aria-label={p.name} aria-pressed={p.key === selected} onClick={() => p.key !== selected && onSelect(p.key)}>
                <div className={p.version.art?.soft ? "art soft" : "art"} ref={p.key === selected ? art : undefined}>
                  {p.version.art ? <img src={p.version.art.url} style={{ objectPosition: p.version.art.focus }} loading={Math.abs(i - at) < size.room ? "eager" : "lazy"} decoding="async" alt="" /> : <Mark />}
                </div>
                <span>
                  <LoaderIcon name={p.loader} />
                  <b>{p.name === usual(p.id, p.loader) ? p.id : p.name}</b>
                </span>
              </button>
            ))}
            <section className="hero" key={selected} data-new={moved.current ? undefined : ""}>
              {children}
            </section>
          </div>
        )}
      </div>
      <button className="floe all" onClick={onAll} data-hint={`All ${total} versions`} aria-label={`All ${total} versions`}>
        {behind && <img key={behind.thumb} className="through" src={behind.thumb} style={{ objectPosition: behind.focus }} alt="" />}
        <i data-hint-spot>
          <Blocks />
        </i>
      </button>
    </main>
  )
}