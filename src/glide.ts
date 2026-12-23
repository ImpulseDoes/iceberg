import { type RefObject, useCallback, useEffect, useRef } from "react"

const SMOOTH = 0.13
const REST = 110

export function useGlide(ref: RefObject<HTMLElement | null>) {

  const s = useRef({ pos: 0, speed: 0, target: 0, then: 0, frame: 0, rest: 0 }).current

  const glide = useCallback((left: number, instant = false) => {

    const el = ref.current

    if (!el) return

    if (!s.frame) [s.pos, s.speed] = [el.scrollLeft, 0]

    s.target = Math.min(el.scrollWidth - el.clientWidth, Math.max(0, left))

    if (instant || "still" in document.documentElement.dataset || matchMedia("(prefers-reduced-motion: reduce)").matches) {

      cancelAnimationFrame(s.frame)

      s.frame = 0
      el.removeAttribute("data-moving")
      el.scrollLeft = s.pos = s.target

      return

    }

    if (s.frame) return

    const step = (now: number) => {

      const dt = Math.min(0.032, Math.max(0.001, (now - s.then) / 1000))

      s.then = now

      const w = 2 / SMOOTH
      const gap = s.pos - s.target
      const pull = (s.speed + w * gap) * dt
      const decay = Math.exp(-w * dt)

      s.speed = (s.speed - w * pull) * decay
      s.pos = s.target + (gap + pull) * decay

      const done = Math.abs(s.pos - s.target) < 0.4 && Math.abs(s.speed) < 12

      if (done) s.pos = s.target

      el.scrollLeft = s.pos
      s.frame = done ? 0 : requestAnimationFrame(step)

      if (done) el.removeAttribute("data-moving")

    }

    s.then = performance.now()
    el.setAttribute("data-moving", "")
    s.frame = requestAnimationFrame(step)

  }, [ref, s])

  useEffect(() => {

    const el = ref.current!
    const card = () => (el.children[1] as HTMLElement).offsetLeft

    const wheel = (e: WheelEvent) => {

      if ((e.target as Element).closest("[popover]")) return

      el.querySelector<HTMLElement>(":popover-open")?.hidePopover()
      e.preventDefault()

      const raw = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY
      const pixels = e.deltaMode === WheelEvent.DOM_DELTA_LINE ? raw * 33 : raw

      glide((s.frame ? s.target : el.scrollLeft) + (pixels / 100) * card())
      clearTimeout(s.rest)

      s.rest = window.setTimeout(() => {

        const at = Math.round(s.target / card()) * card()
        const end = el.scrollWidth - el.clientWidth

        if (s.target < end - 1) glide(at)

      }, REST)

    }

    el.addEventListener("wheel", wheel, { passive: false })

    let width = card()

    const resize = new ResizeObserver(() => {

      if (card() === width) return

      const at = Math.round((s.frame ? s.target : el.scrollLeft) / width)

      width = card()

      glide(at * width, true)

    })

    resize.observe(el)

    return () => {

      resize.disconnect()
      el.removeEventListener("wheel", wheel)
      clearTimeout(s.rest)
      cancelAnimationFrame(s.frame)
      s.frame = 0

    }

  }, [ref, glide, s])

  return glide

}