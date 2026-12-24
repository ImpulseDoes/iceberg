import { useEffect, useLayoutEffect, useRef, useState } from "react"
import type { Page } from "./app"
import { still } from "./still"

const ORDER: Page[] = ["Home", "Versions", "Browse", "Stats", "Settings", "Account"]
const TIME = 460
const EASE = "cubic-bezier(0.32, 0.72, 0, 1)"
const REST = 700
const WARM = 1200

type Sheet = {
  page: Page,
  slot: number,
  slid: boolean,
}

type Props = {
  page: Page,
  warm: React.ReactNode[] | false,
  children: React.ReactNode,
}

export function Stage({ page, warm, children }: Props) {

  const track = useRef<HTMLDivElement>(null)
  const move = useRef<Animation>(undefined)
  const seen = useRef(new Map<Page, React.ReactNode>())
  const [at, setAt] = useState(page)
  const [sheets, setSheets] = useState<Sheet[]>([{ page, slot: 0, slid: false }])

  const [warming, setWarming] = useState(false)
  const ready = !!warm

  if (at !== page) {

    const slots = sheets.map((s) => s.slot)
    const slot = ORDER.indexOf(page) > ORDER.indexOf(at) ? Math.max(...slots) + 1 : Math.min(...slots) - 1

    setAt(page)

    if (!sheets.some((s) => s.page === page)) setSheets([...sheets, { page, slot, slid: true }])

  }

  useLayoutEffect(() => {

    seen.current.set(page, children)

  }, [page, children])

  useLayoutEffect(() => {

    const el = track.current!
    const to = sheets.find((s) => s.page === at)!.slot

    if (sheets.length === 1) {

      move.current?.cancel()
      move.current = undefined

      return

    }

    const settle = () => {

      seen.current = new Map([...seen.current].filter(([p]) => p === at))
      setSheets([{ page: at, slot: 0, slid: true }])

    }

    if (still()) return settle()

    const from = new DOMMatrix(getComputedStyle(el).transform).m41 / el.clientWidth
    const next = el.animate({ transform: [`translateX(${from * 100}%)`, `translateX(${to * -100}%)`] }, { duration: TIME, easing: EASE, fill: "forwards" })

    move.current?.cancel()
    move.current = next
    next.onfinish = settle

  }, [at, sheets])

  useEffect(() => {

    if (!ready || still()) return

    const start = setTimeout(() => setWarming(true), REST)
    const stop = setTimeout(() => setWarming(false), REST + WARM)

    return () => {

      clearTimeout(start)
      clearTimeout(stop)

    }

  }, [ready])

  return (
    <div className="stage">
      {warm && warming && sheets.length === 1 && warm.map((node, i) => (
        <div key={i} className="sheet warm" inert aria-hidden="true">
          {node}
        </div>
      ))}
      <div className="reel" ref={track}>
        {sheets.map((s) => (
          <div key={s.page} className="sheet" data-slid={s.slid ? "" : undefined} inert={s.page !== page} style={{ left: `${s.slot * 100}%` }}>
            {s.page === page ? children : seen.current.get(s.page)}
          </div>
        ))}
      </div>
    </div>
  )
}