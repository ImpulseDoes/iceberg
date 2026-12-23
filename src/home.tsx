import { useLayoutEffect, useRef } from "react"
import type { Pick } from "./app"
import { LOADERS, type Loader, type Version } from "./catalog"
import { useGlide } from "./glide"
import { Block, Blocks, LoaderIcon, Mark } from "./icons"
import { Menu } from "./menu"
import { Play, type Run } from "./play"
import { Tune } from "./tune"

export type Slot = Pick & { family: string, version: Version, versions: Version[] }

type Props = {
  shelf: Slot[],
  pick: Slot,
  total: number,
  run?: Run,
  onSelect: (family: string) => void,
  onVersion: (v: Version) => void,
  onLoader: (l: Loader) => void,
  onAll: () => void,
  onLaunch: () => void,
}

export const title = (p: Pick) => (p.loader === "Vanilla" ? p.id : `${p.id} ${p.loader}`)

type StripProps = { selected: string, shelf: Slot[], onSelect: Props["onSelect"], onVersion: Props["onVersion"] }

function Strip({ shelf, selected, onSelect, onVersion }: StripProps) {

  const root = useRef<HTMLDivElement>(null)
  const mounted = useRef(false)
  const glide = useGlide(root)

  useLayoutEffect(() => {

    const el = root.current!
    const card = el.querySelector<HTMLElement>("[data-on]")

    if (card && (card.offsetLeft < el.scrollLeft - 1 || card.offsetLeft + card.offsetWidth > el.scrollLeft + el.clientWidth + 1))
      glide(card.offsetLeft, !mounted.current)

    mounted.current = true

  }, [selected, glide])

  return (
    <div className="strip" ref={root}>
      {shelf.map((p) => (
        <div key={p.family} className="card" data-on={p.family === selected ? "" : undefined}>
          <button className="face" aria-label={title(p)} aria-pressed={p.family === selected} onClick={() => onSelect(p.family)}>
            {p.version.art ? <img src={p.version.art.thumb} style={{ objectPosition: p.version.art.focus }} alt="" /> : <Mark />}
            <span>
              {p.id}
              <LoaderIcon name={p.loader} />
              {p.loader !== "Vanilla" && p.loader}
            </span>
          </button>
          {p.family === selected && <Tune family={p.family} versions={p.versions} value={p.id} onChange={onVersion} />}
        </div>
      ))}
    </div>
  )

}

export function Home({ shelf, pick, total, run, onSelect, onVersion, onLoader, onAll, onLaunch }: Props) {

  const { version } = pick

  return (
    <main className="home">
      <section className="hero">
        <h1>{title(pick)}</h1>
        <p>{version.drop ?? version.date.toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric" })}</p>
        <div className="actions">
          <Play pick={pick} run={run} onLaunch={onLaunch} />
          <Menu label="Mod loader" value={pick.loader} options={LOADERS} usable={version.loaders} note={`not on ${version.id}`} onChange={onLoader} icon={<Block />} glyph={(l) => <LoaderIcon name={l} />} />
        </div>
      </section>
      <section className="shelf">
        <Strip shelf={shelf} selected={pick.family} onSelect={onSelect} onVersion={onVersion} />
        <button className="card all" onClick={onAll} data-hint={`All ${total} versions`} aria-label={`All ${total} versions`}>
          <Blocks />
        </button>
      </section>
    </main>
  )
}