import { usual, type Art, type Loader, type Version } from "./catalog"
import { Arrow, LoaderIcon, Mark } from "./icons"
import { Menu } from "./menu"
import { Play, type Run } from "./play"

export type Install = {
  version: Version,
  loader: Loader,
}

export type Shelf = {
  installs: Install[],
  picks: Record<string, { id: string, loader: Loader }>,
  selected: string,
  run?: Run,
  tall?: boolean,
  onPick: (i: Install) => void,
  onView: (i: Install) => void,
  onLaunch: (i: Install) => void,
}

const SIZES = "((min-width: 1400px) or (min-height: 900px)) 1920px, 720px"
const sources = (art: Art) => ({ src: art.thumb, srcSet: `${art.thumb} 720w, ${art.url} 1920w`, sizes: SIZES })
const name = (i: Install) => usual(i.version.id, i.loader)

export function Installed({ installs, picks, selected, run, tall, onPick, onView, onLaunch }: Shelf) {

  const families = [...new Set(installs.map((i) => i.version.family))].map((family) => {

    const all = installs.filter((i) => i.version.family === family)
    const pick = picks[family]

    return { family, all, shown: all.find((i) => i.version.id === pick?.id && i.loader === pick.loader) ?? all[0] }

  })

  const open = families.find((f) => f.family === selected) ?? families[0]
  const { shown } = open
  const { version } = shown
  const columns = Math.min(3, Math.max(1, Math.ceil(families.length / 2)))
  const wide = families.length > 1 && families.length % 2 === 1 && families.length < 6

  return (
    <section className={tall ? "installed tall" : "installed"} aria-label="Installed versions">
      <div className="cards" style={{ gridTemplateColumns: `repeat(${families.length === 2 ? 2 : columns}, 1fr)` }}>
        {families.map(({ family, shown: i }, n) => {

          const big = tall || families.length === 1 || (wide && n === 0)
          const art = i.version.art

          return (
            <div key={family} className="card" data-on={family === open.family ? "" : undefined} style={{ gridColumn: wide && n === 0 ? "span 2" : undefined }}>
              <button className="face" aria-pressed={family === open.family} aria-label={name(i)} onClick={() => onPick(i)}>
                {art ? <img {...(big ? sources(art) : { src: art.thumb })} style={{ objectPosition: art.focus }} decoding="async" alt="" /> : <Mark />}
                <em>
                  <LoaderIcon name={i.loader} />
                  {i.loader}
                </em>
                <span>{i.version.id}</span>
              </button>
            </div>
          )

        })}
      </div>
      <aside className="panel">
        <div className="cover">{version.art ? <img {...(tall ? sources(version.art) : { src: version.art.thumb })} style={{ objectPosition: version.art.focus }} decoding="async" alt="" /> : <Mark />}</div>
        <h2>{version.drop ?? version.id}</h2>
        {version.about && <p>{version.about}</p>}
        <div className="row">
          Version
          {open.all.length > 1 ? (
            <Menu label="Installed version" value={name(shown)} options={open.all.map(name)} onChange={(o) => onPick(open.all.find((i) => name(i) === o)!)} />
          ) : (
            <b>{name(shown)}</b>
          )}
        </div>
        <div className="row">
          <Play pick={{ id: version.id, loader: shown.loader }} run={run} onLaunch={() => onLaunch(shown)} />
          <button className="secondary" onClick={() => onView(shown)}>
            View
            <Arrow />
          </button>
        </div>
      </aside>
    </section>
  )
}