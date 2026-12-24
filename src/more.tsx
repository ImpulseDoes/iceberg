import { useState } from "react"
import { Blank, Box, Copy, Dots, Folder, Pencil, Trash } from "./icons"
import { useMenu } from "./menu"

type Props = {
  own: boolean,
  onMods: () => void,
  onRename: () => void,
  onDuplicate: () => void,
  onFresh: () => void,
  onFolder: () => void,
  onDelete: () => void,
}

export function More({ own, onMods, onRename, onDuplicate, onFresh, onFolder, onDelete }: Props) {

  const { open, setOpen, root, keys } = useMenu()
  const [sure, setSure] = useState(false)

  const deeds = [
    ["Mods and packs", <Box />, onMods],
    ["Rename", <Pencil />, onRename],
    ["Duplicate", <Copy />, onDuplicate],
    ["New empty instance", <Blank />, onFresh],
    ["Open folder", <Folder />, onFolder],
  ] as const

  const act = (deed: () => void) => {

    setOpen(false)
    deed()

  }

  return (
    <div className="menu" ref={root} onKeyDown={keys}>
      <button type="button" className="secondary icon" data-hint="Mods, rename and more" data-hint-side="right" aria-haspopup="menu" aria-expanded={open} aria-label="Instance options" onClick={() => (setSure(false), setOpen(!open))}>
        <Dots />
      </button>
      {open && (
        <div role="menu" aria-label="Instance options">
          {deeds.map(([name, icon, deed]) => (
            <button key={name} type="button" role="menuitem" onClick={() => act(deed)}>
              {icon}
              {name}
            </button>
          ))}
          {own && (
            <button type="button" role="menuitem" className="grave" onClick={() => (sure ? act(onDelete) : setSure(true))}>
              <Trash />
              {sure ? "Really delete it?" : "Delete"}
            </button>
          )}
        </div>
      )}
    </div>
  )
}