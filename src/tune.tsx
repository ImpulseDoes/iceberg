import { useId, useState } from "react"
import { DROPS, type Version } from "./catalog"
import { Check, Sliders } from "./icons"

type Props = {
  family: string,
  versions: Version[],
  value: string,
  onChange: (v: Version) => void,
}

const WIDTH = 262
const day = (d: Date) => d.toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" })

export function Tune({ family, versions, value, onChange }: Props) {

  const id = useId()
  const [open, setOpen] = useState(false)

  const place = (e: React.ToggleEvent<HTMLDivElement>) => {

    if (e.newState !== "open") return

    const button = e.currentTarget.previousElementSibling!
    const box = button.getBoundingClientRect()
    const zoom = button.currentCSSZoom

    e.currentTarget.style.right = `${Math.min((innerWidth - box.right) / zoom, innerWidth / zoom - WIDTH - 12)}px`
    e.currentTarget.style.width = `${WIDTH}px`
    e.currentTarget.style.bottom = `${(innerHeight - box.top) / zoom + 4}px`
    setOpen(true)

  }

  const settle = (e: React.ToggleEvent<HTMLDivElement>) => {

    if (e.newState === "open") e.currentTarget.querySelector<HTMLElement>("[aria-checked=true]")?.focus()

    else setOpen(false)

  }

  const keys = (e: React.KeyboardEvent<HTMLDivElement>) => {

    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return

    e.preventDefault()

    const items = [...e.currentTarget.querySelectorAll("button")]
    const at = items.indexOf(document.activeElement as HTMLButtonElement) + (e.key === "ArrowDown" ? 1 : -1)

    items[(at + items.length) % items.length].focus()

  }

  return (
    <>
      <button className="tune" popoverTarget={id} aria-label={`Choose a ${family} version`} data-hint={`${family} versions`} data-hint-gap="0" aria-expanded={open}>
        <Sliders />
      </button>
      <div popover="auto" id={id} className="list" role="menu" aria-label={`${family} versions`} onBeforeToggle={place} onToggle={settle} onKeyDown={keys}>
        {open && versions.map((v) => (
          <button
            key={v.id}
            role="menuitemradio"
            aria-checked={v.id === value}
            onClick={(e) => {

              e.currentTarget.closest<HTMLElement>("[popover]")!.hidePopover()
              onChange(v)

            }}
          >
            <b>{v.id}</b>
            <small>{(v.kind === "release" && DROPS[v.id]) || day(v.date)}</small>
            {v.id === value && <Check />}
          </button>
        ))}
      </div>
    </>
  )
}