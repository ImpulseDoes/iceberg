import { useEffect, useRef, useState } from "react"
import { Check, Chevron } from "./icons"

type Props<T extends string> = {
  label: string,
  value: T,
  options: T[],
  usable?: T[],
  note?: string,
  onChange: (v: T) => void,
  icon?: React.ReactNode,
  glyph?: (v: T) => React.ReactNode,
  say?: (v: T) => string,
}

export function useMenu() {

  const [open, setOpen] = useState(false)
  const root = useRef<HTMLDivElement>(null)

  useEffect(() => {

    if (!open) return

    root.current?.querySelector<HTMLElement>("[aria-checked=true], [role=menuitem]")?.focus()

    const away = (e: PointerEvent) => !root.current?.contains(e.target as Node) && setOpen(false)

    addEventListener("pointerdown", away)

    return () => removeEventListener("pointerdown", away)

  }, [open])

  const keys = (e: React.KeyboardEvent) => {

    if (!open) return

    if (e.key === "Escape") {

      setOpen(false)
      root.current?.querySelector("button")?.focus()

    }

    if (e.key === "ArrowDown" || e.key === "ArrowUp") {

      e.preventDefault()

      const items = [...root.current!.querySelectorAll<HTMLElement>("[role^=menuitem]:enabled")]
      const step = e.key === "ArrowDown" ? 1 : -1

      items[(items.indexOf(document.activeElement as HTMLElement) + step + items.length) % items.length].focus()

    }

  }

  return { open, setOpen, root, keys }

}

export function Menu<T extends string>({ label, value, options, usable = options, note, onChange, icon, glyph, say = (v) => v }: Props<T>) {

  const { open, setOpen, root, keys } = useMenu()

  return (
    <div className="menu" ref={root} onKeyDown={keys}>
      <button type="button" className={icon ? "secondary icon" : "secondary"} data-hint={icon ? label : undefined} data-hint-value={say(value)} data-hint-side="right" aria-haspopup="menu" aria-expanded={open} aria-label={`${label}: ${say(value)}`} onClick={() => setOpen(!open)}>
        {icon ?? (
          <>
            {glyph?.(value)}
            {say(value)}
            <Chevron />
          </>
        )}
      </button>
      {open && (
        <div role="menu" aria-label={label}>
          {options.map((o) => (
            <button
              key={o}
              type="button"
              role="menuitemradio"
              aria-checked={o === value}
              disabled={!usable.includes(o)}
              onClick={() => {

                onChange(o)
                setOpen(false)

              }}
            >
              {glyph?.(o)}
              {say(o)}
              {!usable.includes(o) && <small>{note}</small>}
              {o === value && <Check />}
            </button>
          ))}
        </div>
      )}
    </div>
  )
}