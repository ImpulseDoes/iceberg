import { type RefObject, useCallback, useEffect, useRef } from "react"
import { still } from "./still"

const SMOOTH = 0.13
const REST = 110
const SLOP = 5
const THROW = 0.2
const FLICK = 250

export function useGlide(ref: RefObject<HTMLElement | null>, pitch?: RefObject<number>, roll = true) {

  const s = useRef({ pos: 0, speed: 0, target: 0, then: 0, frame: 0, rest: 0 }).current

  const glide = useCallback((left: number, instant = false, speed = 0) => {

    const el = ref.current

    if (!el) return

    if (!s.frame) [s.pos, s.speed] = [el.scrollLeft, speed]

    s.target = Math.min(el.scrollWidth - el.clientWidth, Math.max(0, left))

    if (instant || still()) {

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
    const card = () => pitch?.current ?? (el.children[1] as HTMLElement).offsetLeft

    let hold: { id: number, x: number, from: number, at: number, speed: number, then: number, moved: boolean } | undefined

    const down = (e: PointerEvent) => {

      if (e.button || e.pointerType === "touch" || (e.target as Element).closest("[popover], [role=menu], input")) return

      hold = { id: e.pointerId, x: e.clientX, from: el.scrollLeft, at: el.scrollLeft, speed: 0, then: e.timeStamp, moved: false }

    }

    const move = (e: PointerEvent) => {

      if (!hold || e.pointerId !== hold.id) return

      if (!hold.moved) {

        if (Math.abs(e.clientX - hold.x) < SLOP) return

        el.querySelector<HTMLElement>(":popover-open")?.hidePopover()
        el.setPointerCapture(e.pointerId)
        el.setAttribute("data-moving", "")
        el.setAttribute("data-held", "")
        clearTimeout(s.rest)
        cancelAnimationFrame(s.frame)

        s.frame = 0
        hold.x = e.clientX
        hold.from = hold.at = el.scrollLeft
        hold.then = e.timeStamp
        hold.moved = true

        return

      }

      const end = el.scrollWidth - el.clientWidth
      const at = Math.min(end, Math.max(0, hold.from - (e.clientX - hold.x) / el.currentCSSZoom))
      const dt = Math.max(1, e.timeStamp - hold.then) / 1000
      const mix = 1 - Math.exp(-dt / 0.03)

      hold.speed += ((at - hold.at) / dt - hold.speed) * mix
      hold.at = el.scrollLeft = at
      hold.then = e.timeStamp

    }

    const drop = (e: PointerEvent) => {

      if (!hold || e.pointerId !== hold.id) return

      const { moved, at, then } = hold
      const speed = e.timeStamp - then > 80 ? 0 : hold.speed

      hold = undefined

      if (!moved) return

      el.removeAttribute("data-held")
      el.removeAttribute("data-moving")

      const snap = Math.abs(speed) < FLICK ? Math.round : speed > 0 ? Math.ceil : Math.floor

      const to = at + speed * THROW
      const end = el.scrollWidth - el.clientWidth
      const last = Math.floor(end / card()) * card()

      glide(speed > -FLICK && to > (last + end) / 2 ? end : snap(to / card()) * card(), false, speed)

    }

    const wheel = (e: WheelEvent) => {

      if ((e.target as Element).closest("[popover]")) return

      if (hold?.moved) return e.preventDefault()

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

    if (roll) el.addEventListener("wheel", wheel, { passive: false })

    el.addEventListener("pointerdown", down)
    el.addEventListener("lostpointercapture", drop)

    for (const type of ["pointerup", "pointercancel"] as const) addEventListener(type, drop)

    addEventListener("pointermove", move)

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
      el.removeEventListener("pointerdown", down)
      el.removeEventListener("lostpointercapture", drop)

      for (const type of ["pointerup", "pointercancel"] as const) removeEventListener(type, drop)

      removeEventListener("pointermove", move)
      clearTimeout(s.rest)
      cancelAnimationFrame(s.frame)
      s.frame = 0

    }

  }, [ref, pitch, roll, glide, s])

  return glide

}