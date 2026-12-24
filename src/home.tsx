import { useLayoutEffect, useRef, useState } from "react"
import type { Pick } from "./app"
import { LOADERS, usual, type Loader, type Version } from "./catalog"
import { Columns } from "./columns"
import { useGlide } from "./glide"
import { Block, Blocks, LoaderIcon, Mark } from "./icons"
import { Menu } from "./menu"
import { More } from "./more"
import { Play, type Run } from "./play"
import { Title } from "./title"
import { Tune } from "./tune"

export type Slot = Pick & { key: string, name: string, family: string, version: Version, versions: Version[] }

type Props = {
  shelf: Slot[],
  pick: Slot,
  total: number,
  run?: Run,
  classic: boolean,
  drift: boolean,
  onSelect: (key: string) => void,
  onVersion: (v: Version) => void,
  onLoader: (l: Loader) => void,
  onAll: () => void,
  onLaunch: () => void,
  onMods: () => void,
  onRename: (name: string) => Promise<unknown>,
  onDuplicate: () => Promise<string | undefined>,
  onFresh: () => Promise<string | undefined>,
  onFolder: () => void,
  onDelete: () => void,
}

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
        <div key={p.key} className="card" data-on={p.key === selected ? "" : undefined}>
          <button className="face" aria-label={p.name} aria-pressed={p.key === selected} onClick={() => onSelect(p.key)}>
            {p.version.art ? <img src={p.version.art.thumb} style={{ objectPosition: p.version.art.focus }} alt="" /> : <Mark />}
            {p.name === usual(p.id, p.loader) ? (
              <span>
                {p.id}
                <LoaderIcon name={p.loader} />
                {p.loader !== "Vanilla" && p.loader}
              </span>
            ) : (
              <span className="named">
                <i>{p.name}</i>
                <LoaderIcon name={p.loader} />
              </span>
            )}
          </button>
          {p.key === selected && !p.instance && <Tune family={p.family} versions={p.versions} value={p.id} onChange={onVersion} />}
        </div>
      ))}
    </div>
  )

}

export function Home({ shelf, pick, total, run, classic, drift, onSelect, onVersion, onLoader, onAll, onLaunch, onMods, onRename, onDuplicate, onFresh, onFolder, onDelete }: Props) {

  const { version } = pick
  const [naming, setNaming] = useState<string>()
  const plain = usual(pick.id, pick.loader)
  const about = version.drop ?? version.date.toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric" })

  const settle = async (name?: string) => {

    if (name !== undefined) await onRename(name)

    setNaming((now) => (now === pick.key ? undefined : now))

  }

  const hero = (
    <>
      <Title key={pick.key} name={pick.name} usual={plain} editing={naming === pick.key} onEdit={() => setNaming(pick.key)} onDone={settle} />
      <p>{pick.name === plain ? about : `${plain} · ${about}`}</p>
      <div className="actions">
        <Play pick={pick} run={run} onLaunch={onLaunch} />
        {!pick.instance && <Menu label="Mod loader" value={pick.loader} options={LOADERS} usable={version.loaders} note={`not on ${version.id}`} onChange={onLoader} icon={<Block />} glyph={(l) => <LoaderIcon name={l} />} />}
        {!classic && !pick.instance && <Tune family={pick.family} versions={pick.versions} value={pick.id} onChange={onVersion} />}
        <More
          key={pick.key}
          own={!!pick.instance}
          onMods={onMods}
          onRename={() => setNaming(pick.key)}
          onDuplicate={() => onDuplicate().then(setNaming)}
          onFresh={() => onFresh().then(setNaming)}
          onFolder={onFolder}
          onDelete={onDelete}
        />
      </div>
    </>
  )

  if (!classic) return (
    <Columns shelf={shelf} selected={pick.key} total={total} drift={drift} onSelect={onSelect} onAll={onAll}>
      {hero}
    </Columns>
  )

  return (
    <main className="home">
      <section className="hero">{hero}</section>
      <section className="shelf">
        <Strip shelf={shelf} selected={pick.key} onSelect={onSelect} onVersion={onVersion} />
        <button className="card all" onClick={onAll} data-hint={`All ${total} versions`} aria-label={`All ${total} versions`}>
          <Blocks />
        </button>
      </section>
    </main>
  )
}