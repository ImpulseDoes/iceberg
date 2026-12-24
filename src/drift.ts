import { type RefObject, useEffect, useRef } from "react"

const REACH = 0.01
const SMOOTH = 0.18

export function useDrift(ref: RefObject<HTMLElement | null>, on: boolean) {

  const s = useRef({ x: 0, y: 0, toX: 0, toY: 0, then: 0, frame: 0 }).current

  useEffect(() => {

    const step = (now: number) => {

      const mix = 1 - Math.exp(-Math.min(0.05, (now - s.then) / 1000) / SMOOTH)

      s.then = now
      s.x += (s.toX - s.x) * mix
      s.y += (s.toY - s.y) * mix

      const done = Math.hypot(s.toX - s.x, s.toY - s.y) < 0.05

      if (done) [s.x, s.y] = [s.toX, s.toY]

      if (ref.current) ref.current.style.transform = s.x || s.y ? `translate3d(${s.x.toFixed(2)}px, ${s.y.toFixed(2)}px, 0)` : ""

      s.frame = done ? 0 : requestAnimationFrame(step)

    }

    const aim = (x: number, y: number) => {

      s.toX = x
      s.toY = y

      if (s.frame) return

      s.then = performance.now()
      s.frame = requestAnimationFrame(step)

    }

    if (!on || matchMedia("(prefers-reduced-motion: reduce)").matches) return aim(0, 0)

    const move = (e: PointerEvent) => {

      const side = (at: number, size: number) => 1 - 2 * Math.min(1, Math.max(0, at / size))

      aim(side(e.clientX, innerWidth) * innerWidth * REACH, side(e.clientY, innerHeight) * innerWidth * REACH)

    }

    addEventListener("pointermove", move)

    return () => removeEventListener("pointermove", move)

  }, [ref, on, s])

  useEffect(() => () => {

    cancelAnimationFrame(s.frame)
    s.frame = 0

  }, [s])

}