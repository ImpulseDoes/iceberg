import { useEffect, useRef } from "react"

const DELAY = 350
const WARM = 300
const EDGE = 8
const GAP = 9

export function Hint() {

  const ref = useRef<HTMLDivElement>(null)

  useEffect(() => {

    const box = ref.current!
    const [label, value] = box.querySelectorAll("span")
    const stop = new AbortController()
    const on = { signal: stop.signal, capture: true, passive: true }

    let anchor: HTMLElement | null = null
    let timer = 0
    let hiddenAt = -WARM

    const show = () => {

      if (!anchor?.isConnected || anchor.ariaExpanded === "true") return

      const { hint, hintValue = "", hintSide = "top", hintGap = GAP } = anchor.dataset

      label.textContent = hint!
      value.textContent = hintValue
      box.dataset.side = hintSide

      const a = (anchor.querySelector("[data-hint-spot]") ?? anchor).getBoundingClientRect()
      const [w, h] = [box.offsetWidth, box.offsetHeight]
      const middle = a.left + a.width / 2
      const x = hintSide === "right" ? a.right + Number(hintGap) : Math.max(EDGE, Math.min(middle - w / 2, innerWidth - w - EDGE))
      const y = hintSide === "right" ? a.top + (a.height - h) / 2 : hintSide === "bottom" ? a.bottom + Number(hintGap) : a.top - h - Number(hintGap)

      box.style.left = `${Math.round(x)}px`
      box.style.top = `${Math.round(y)}px`
      box.style.setProperty("--at", `${Math.round(middle - Math.round(x))}px`)
      box.dataset.on = ""

    }

    const hide = () => {

      clearTimeout(timer)

      if (box.dataset.on === undefined) return

      delete box.dataset.on

      hiddenAt = performance.now()

    }

    const move = (next: HTMLElement | null, wait: number) => {

      if (next === anchor) return

      hide()
      anchor = next

      if (next) timer = window.setTimeout(show, performance.now() - hiddenAt < WARM ? 0 : wait)

    }

    const find = (t: EventTarget | null) => (t instanceof Element ? t.closest<HTMLElement>("[data-hint]") : null)

    document.addEventListener("pointerover", (e) => e.pointerType !== "touch" && move(find(e.target), DELAY), on)
    document.documentElement.addEventListener("pointerleave", () => move(null, 0), { signal: stop.signal })
    document.addEventListener("focusin", (e) => (e.target as Element).matches(":focus-visible") && move(find(e.target), 0), on)
    document.addEventListener("focusout", (e) => find(e.target) === anchor && !anchor?.matches(":hover") && move(null, 0), on)

    for (const type of ["pointerdown", "keydown", "wheel"]) document.addEventListener(type, hide, on)

    addEventListener("blur", (e) => e.target === window && hide(), on)
    addEventListener("resize", hide, on)

    return () => {

      stop.abort()
      clearTimeout(timer)

    }

  }, [])

  return (
    <div className="hint" ref={ref} aria-hidden="true">
      <span />
      <span />
      <i />
    </div>
  )
}