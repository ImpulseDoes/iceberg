import { invoke } from "@tauri-apps/api/core"
import { useEffect, useMemo, useState } from "react"
import type { Loader, Version } from "./catalog"
import { LoaderIcon, Mark } from "./icons"
import type { Instance } from "./modrinth"
import { themeOf, type Theme } from "./themes"

type Session = {
  instance: string,
  name: string,
  game: string,
  loader: Loader,
  start?: string,
  end?: number,
  seconds: number,
}

type Count = {
  total: number,
  most: string | null,
}

type Data = {
  sessions: Session[],
  worlds: {
    count: number,
    distance: Count,
    mined: Count,
    killed: Count,
    crafted: Count,
    jumps: number,
    deaths: number,
  },
  art: Record<string, string[]>,
}

let known: Data | undefined

const looks = new Map<Theme, Record<string, string>>()
const DAYS = 14
const ROWS = 4
const STEPS = [5, 10, 15, 30, 60, 120, 180, 240, 360]
const EVEREST = 8849
const LEAP = 1.25
const LEAFY = /leaves|fern|vine|lily_pad|^(short_|tall_)?grass$/
const SAME = /(s|fish|cod|salmon|squid|sheep|drowned|bread|leather|paper|string|food|wool|iron|gold|coal)$/
const WAYS: Record<string, string> = {
  walk: "walking",
  sprint: "sprinting",
  crouch: "sneaking",
  fly: "flying",
  aviate: "gliding",
  swim: "swimming",
  climb: "climbing",
  boat: "by boat",
  minecart: "by minecart",
  horse: "on horseback",
  walk_on_water: "wading",
  walk_under_water: "underwater",
}

const many = (n: number, one: string) => `${n.toLocaleString("en-US")} ${one}${n === 1 ? "" : "s"}`
const bare = (id: string) => id.slice(id.indexOf(":") + 1)
const thing = (id: string) => bare(id).replaceAll("_", " ")
const slab = (id: string | null) => (id ? bare(id) : "")
const way = (id: string) => WAYS[bare(id).replace("_one_cm", "")] ?? thing(id).replace(" one cm", "")
const begun = (s: Session) => (s.start ? new Date(s.start) : new Date(s.end! - s.seconds * 1000))
const midnight = (back = 0, now = new Date()) => new Date(now.getFullYear(), now.getMonth(), now.getDate() - back)

function spell(seconds: number) {

  const minutes = Math.round(seconds / 60)
  const hours = Math.floor(minutes / 60)

  if (!minutes) return seconds ? "< 1 m" : "0 m"
  if (!hours) return `${minutes} m`

  return minutes % 60 ? `${hours.toLocaleString("en-US")} h ${minutes % 60} m` : `${hours.toLocaleString("en-US")} h`

}

function far(cm: number) {

  const metres = cm / 100

  if (metres < 1000) return `${Math.round(metres)} m`

  return `${(metres / 1000).toLocaleString("en-US", { maximumFractionDigits: metres < 1e5 ? 1 : 0 })} km`

}

function several(id: string) {

  const one = thing(id)

  if (SAME.test(one)) return one
  if (/(x|ch|sh)$/.test(one)) return `${one}es`
  if (/[^aeiou]y$/.test(one)) return `${one.slice(0, -1)}ies`

  if (one.endsWith("man")) return `${one.slice(0, -3)}men`
  if (one.endsWith("f")) return `${one.slice(0, -1)}ves`

  return `${one}s`

}

function when(date: Date) {

  if (date >= midnight()) return "today"
  if (date >= midnight(1)) return "yesterday"

  const year = date.getFullYear() === new Date().getFullYear() ? undefined : "numeric"

  return date.toLocaleDateString("en-GB", { day: "numeric", month: "long", year })

}

function Towers({ sessions, theme }: { sessions: Session[], theme: Theme }) {

  const [, setReady] = useState<Theme>()
  const textures = looks.get(theme)

  useEffect(() => {

    if (looks.has(theme)) return

    const keep = (next: Record<string, string>) => {

      looks.set(theme, next)
      setReady(theme)

    }

    invoke<Record<string, string>>("textures", { names: [theme.top, theme.side, theme.deep] }).then(keep, () => keep({}))

  }, [theme])

  const days = Array.from({ length: DAYS }, (_, i) => {

    const from = midnight(DAYS - 1 - i)
    const to = midnight(DAYS - 2 - i)
    const seconds = sessions.reduce((sum, s) => (begun(s) >= from && begun(s) < to ? sum + s.seconds : sum), 0)

    return { from, seconds, today: i === DAYS - 1 }

  })

  const most = Math.max(...days.map((d) => d.seconds))
  const step = STEPS.find((s) => most <= s * 60 * ROWS) ?? 24 * 60
  const full = (d: Date) => d.toLocaleDateString("en-GB", { weekday: "long", day: "numeric", month: "long" })
  const cover = (name: string) => textures?.[name] && `url("${textures[name]}")`

  return (
    <>
      <ol className="towers" aria-label={`Time played in the last ${DAYS} days`}>
        {days.map(({ from, seconds, today }) => {

          const height = Math.ceil(seconds / 60 / step)

          return (
            <li key={+from} data-hint={full(from)} data-hint-value={spell(seconds)} aria-label={`${full(from)}: ${spell(seconds)}`} data-today={today ? "" : undefined}>
              <div>
                {textures && Array.from({ length: height }, (_, row) => (
                  <i key={row} style={{ backgroundColor: theme.tone, backgroundImage: cover(row < height - 2 ? theme.deep : theme.side) }}>
                    {row === height - 1 && <b style={{ backgroundColor: theme.tint ?? theme.under ?? `color-mix(in srgb, ${theme.tone}, #fff 40%)`, backgroundImage: cover(theme.top), backgroundBlendMode: theme.tint && "multiply" }} />}
                  </i>
                ))}
              </div>
              <small>{today ? "Today" : from.toLocaleDateString("en-GB", { weekday: "short" })}</small>
            </li>
          )

        })}
      </ol>
      <p>{most ? `Every block is ${step < 60 ? `${step} minutes` : step === 60 ? "an hour" : `${step / 60} hours`} of play.` : "Nothing built for two weeks. Time to go back?"}</p>
    </>
  )
}

function Block({ faces, id }: { faces?: string[], id: string }) {

  if (!faces) return null

  const tint = LEAFY.test(id) ? "all" : id === "grass_block" ? "top" : undefined

  return (
    <span className={faces.length > 1 ? "cube" : "item"} data-tint={tint} aria-hidden>
      {faces.map((face, i) => <i key={i} style={{ backgroundImage: `url("${face}")` }} />)}
    </span>
  )
}

function Feat({ value, faces, id = "", children }: { value: string, faces?: string[], id?: string, children: React.ReactNode }) {

  return (
    <li>
      <Block faces={faces} id={id} />
      <div>
        <b>{value}</b>
        <p>{children}</p>
      </div>
    </li>
  )
}

export function Stats({ instances = [], version, versions }: { instances?: Instance[], version?: Version, versions: Map<string, Version> }) {

  const [data, setData] = useState(known)
  const [error, setError] = useState<string>()

  useEffect(() => {

    const load = () => {

      invoke<Data>("stats").then((next) => (setData((known = next)), setError(undefined)), (e) => setError(String(e)))

    }

    load()
    addEventListener("focus", load)

    return () => removeEventListener("focus", load)

  }, [])

  const profiles = useMemo(() => {

    const all = data?.sessions ?? []

    return [...new Set(all.map((s) => s.instance))].map((id) => {

      const played = all.filter((s) => s.instance === id)
      const last = played.reduce((a, b) => (begun(b) > begun(a) ? b : a))

      return { id, name: instances.find((i) => i.id === id)?.name ?? last.name, game: last.game, loader: last.loader, last: begun(last), times: played.length, seconds: played.reduce((sum, s) => sum + s.seconds, 0) }

    }).sort((a, b) => b.seconds - a.seconds)

  }, [data, instances])

  if (!data) return <main className="settings stats">{error && <p className="none" role="alert">{error}</p>}</main>

  const { sessions, worlds, art } = data
  const sum = (list: Session[]) => list.reduce((all, s) => all + s.seconds, 0)
  const total = sum(sessions)
  const nights = Math.floor(total / 1200)
  const climb = Math.round(worlds.jumps * LEAP)
  const mostly = ({ most }: Count, say = thing) => (most ? `, mostly ${say(most)}` : "")

  if (!sessions.length && !worlds.count) {

    return (
      <main className="settings stats">
        <p className="none">Nothing here yet. Launch a version from Home and your time will show up.</p>
      </main>
    )

  }

  return (
    <main className="settings stats">
      <div className="played">
        <p>You’ve played for</p>
        <h1>{spell(total)}</h1>
        <p>{nights ? `That’s ${many(nights, "sunrise")} in Minecraft.` : "The first sunrise is still ahead of you."}</p>
      </div>
      <Towers sessions={sessions} theme={themeOf(version)} />
      {!!worlds.count && (
        <>
          <h2>Your adventures</h2>
          <ul className="feats">
            {!!worlds.distance.total && <Feat value={far(worlds.distance.total)} faces={art.distance}>travelled{mostly(worlds.distance, way)}</Feat>}
            {!!worlds.mined.total && <Feat value={worlds.mined.total.toLocaleString("en-US")} faces={art.mined} id={slab(worlds.mined.most)}>blocks mined{mostly(worlds.mined)}</Feat>}
            {!!worlds.killed.total && <Feat value={worlds.killed.total.toLocaleString("en-US")} faces={art.killed}>mobs defeated{mostly(worlds.killed, several)}</Feat>}
            {!!worlds.crafted.total && <Feat value={worlds.crafted.total.toLocaleString("en-US")} faces={art.crafted} id={slab(worlds.crafted.most)}>things crafted{mostly(worlds.crafted, several)}</Feat>}
            {!!worlds.jumps && <Feat value={worlds.jumps.toLocaleString("en-US")} faces={art.jumps}>jumps, {climb < EVEREST * 2 ? `${climb.toLocaleString("en-US")} blocks up` : `as high as ${Math.floor(climb / EVEREST).toLocaleString("en-US")} Everests`}</Feat>}
            <Feat value={worlds.deaths ? worlds.deaths.toLocaleString("en-US") : "Zero"} faces={art.deaths}>{worlds.deaths ? `${worlds.deaths === 1 ? "death" : "deaths"}, and always back for more` : "deaths, still on your first life"}</Feat>
          </ul>
        </>
      )}
      {!!profiles.length && (
        <>
          <h2>Where you played</h2>
          <ul className="places">
            {profiles.map((p) => {

              const scene = versions.get(p.game)?.art

              return (
                <li key={p.id}>
                  <div className="scenery">{scene ? <img src={scene.thumb} style={{ objectPosition: scene.focus }} alt="" loading="lazy" decoding="async" /> : <Mark />}</div>
                  <div>
                    <b>
                      <LoaderIcon name={p.loader} />
                      {p.name}
                    </b>
                    <p>
                      {p.times === 1 ? "Once" : p.times === 2 ? "Twice" : `${p.times.toLocaleString("en-US")} times`}, last one {when(p.last)}
                    </p>
                  </div>
                  <strong>{spell(p.seconds)}</strong>
                </li>
              )
            })}
          </ul>
        </>
      )}
    </main>
  )
}