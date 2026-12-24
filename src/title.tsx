import { useRef } from "react"

type Props = {
  name: string,
  usual: string,
  editing: boolean,
  onEdit: () => void,
  onDone: (name?: string) => void,
}

export function Title({ name, usual, editing, onEdit, onDone }: Props) {

  const done = useRef(false)

  if (!editing) return <h1 onDoubleClick={onEdit}>{name}</h1>

  const finish = (next?: string) => {

    if (done.current) return

    done.current = true
    onDone(next === undefined || next.trim() === name ? undefined : next)

  }

  return (
    <h1>
      <input
        aria-label="Instance name"
        defaultValue={name}
        placeholder={usual}
        maxLength={48}
        spellCheck={false}
        autoFocus
        onFocus={(e) => {

          done.current = false
          e.currentTarget.select()

        }}
        onBlur={(e) => finish(e.currentTarget.value)}
        onKeyDown={(e) => {

          if (e.key === "Enter") finish(e.currentTarget.value)
          if (e.key === "Escape") finish()

        }}
      />
    </h1>
  )
}