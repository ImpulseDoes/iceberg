import { useEffect, useRef, useState } from "react"

const PITCH = 13
const REST = 10
const REACH = 18

type Props = {
  years: number[],
  current?: number,
  steady?: boolean,
  onJump: (year: number, behavior: ScrollBehavior) => void,
}

export function Rail({ years, current, steady, onJump }: Props) {

  const root = useRef<HTMLDivElement>(null)
  const [at, setAt] = useState<number>()
  const [moving, setMoving] = useState(false)

  useEffect(() => {

    if (steady) return

    const scroller = root.current!.closest(".depth")!

    let timer = 0

    const scrolled = () => {

      setMoving(true)
      clearTimeout(timer)
      timer = window.setTimeout(() => setMoving(false), 800)

    }

    scroller.addEventListener("scroll", scrolled, { passive: true })

    return () => {

      scroller.removeEventListener("scroll", scrolled)
      clearTimeout(timer)

    }

  }, [steady])

  const now = years.indexOf(current ?? NaN)
  const near = at === undefined ? undefined : Math.min(years.length - 1, Math.round(at))
  const shown = near ?? ((steady || moving) && now >= 0 ? now : undefined)
  const last = useRef(0)

  if (shown !== undefined) last.current = shown

  const label = Math.min(last.current, years.length - 1)

  const locate = (e: React.PointerEvent) => {

    const y = (e.clientY - root.current!.getBoundingClientRect().top) / root.current!.currentCSSZoom

    return Math.max(0, Math.min(years.length - 1, y / PITCH - 0.5))

  }

  return (
    <div className="rail">
      <div
        className="ticks"
        ref={root}
        role="group"
        aria-label="Jump to year"
        style={{ "--pitch": `${PITCH}px` } as React.CSSProperties}
        onPointerDown={(e) => {

          if (e.button) return

          e.stopPropagation()
          e.currentTarget.setPointerCapture(e.pointerId)
          const to = locate(e)
          setAt(to)
          onJump(years[Math.round(to)], "smooth")

        }}
        onPointerMove={(e) => {

          const to = locate(e)

          setAt(to)

          const dragging = e.currentTarget.hasPointerCapture(e.pointerId)

          if (dragging && Math.round(to) !== near) onJump(years[Math.round(to)], "instant")

        }}
        onPointerLeave={() => setAt(undefined)}
        onKeyDown={(e) => (e.key === "Enter" || e.key === " ") && e.stopPropagation()}
      >
        {years.map((y, i) => (
          <button
            key={y}
            aria-label={`${y}`}
            aria-current={y === current || undefined}
            data-near={i === near ? "" : undefined}
            onClick={(e) => e.detail === 0 && onJump(y, "smooth")}
            onFocus={(e) => e.currentTarget.matches(":focus-visible") && setAt(i)}
            onBlur={() => setAt(undefined)}
          >
            <i style={{ width: REST + (at === undefined ? 0 : REACH * Math.exp(-((i - at) ** 2) / 1.8)) }} />
          </button>
        ))}
        <b data-on={shown !== undefined ? "" : undefined} style={{ top: (label + 0.5) * PITCH, right: `calc(var(--side) + ${REST + 10 + (at === undefined ? 0 : REACH)}px)` }} aria-hidden="true">
          {years[label]}
        </b>
      </div>
    </div>
  )
}