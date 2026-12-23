import { useEffect, useMemo, useRef, useState } from "react"
import { DROPS, groupFamilies, LOADERS, type Family, type Kind, type Version } from "./catalog"
import { LoaderIcon, Mark, Search } from "./icons"
import { Installed, type Install } from "./installed"
import { Menu } from "./menu"
import { Rail } from "./rail"

const KINDS: [Kind, string][] = [
  ["release", "Releases"],
  ["snapshot", "Snapshots"],
  ["old_beta", "Beta"],
  ["old_alpha", "Alpha"],
]

const ANY = "Any loader"
const FILTERS = [ANY, ...LOADERS.slice(1)]
const day = (d: Date) => d.toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" })

type Props = {
  versions: Version[],
  selected: string,
  onChoose: (v: Version) => void,
  shelf: React.ComponentProps<typeof Installed>,
}

function Row({ family, selected, onChoose }: { family: Family, selected: string, onChoose: Props["onChoose"] }) {

  const [peek, setPeek] = useState<Version>()
  const art = (peek ?? family.versions[0]).art

  return (
    <section className={family.versions.length > 8 ? "family wide" : "family"} data-year={family.versions[0].date.getFullYear()}>
      <div className="thumb">{art ? <img src={art.thumb} style={{ objectPosition: art.focus }} alt="" loading="lazy" /> : <Mark />}</div>
      <div>
        <h2>{family.name}</h2>
        <p>{peek ? `${peek.id}, ${day(peek.date)}` : (family.drop ?? day(family.versions[0].date))}</p>
        <div className="chips" onPointerLeave={() => setPeek(undefined)}>
          {family.versions.map((v) => (
            <button
              key={v.id}
              aria-pressed={v.id === selected}
              onPointerEnter={() => setPeek(v)}
              onFocus={() => setPeek(v)}
              onBlur={() => setPeek(undefined)}
              onClick={() => onChoose(v)}
            >
              {v.id}
              {v.kind === "release" && DROPS[v.id] && DROPS[v.id] !== family.drop && <small>{DROPS[v.id]}</small>}
            </button>
          ))}
        </div>
      </div>
    </section>
  )

}

export function Versions({ versions, selected, onChoose, shelf }: Props) {

  const [kind, setKind] = useState<Kind>(() => versions.find((v) => v.id === selected)?.kind ?? "release")
  const [query, setQuery] = useState("")
  const [loader, setLoader] = useState(ANY)
  const scroller = useRef<HTMLDivElement>(null)

  const matching = useMemo(() => {

    const q = query.trim().toLowerCase()

    const named = (v: Version) => !q || [v.id, v.family, v.drop].some((x) => x?.toLowerCase().includes(q))

    return versions.filter((v) => (loader === ANY || (v.loaders as string[]).includes(loader)) && named(v))

  }, [versions, query, loader])

  const families = useMemo(() => groupFamilies(matching.filter((v) => v.kind === kind)), [matching, kind])

  const installs = useMemo(() => {

    const found = new Set(matching)

    return shelf.installs.filter((i: Install) => i.version.kind === kind && found.has(i.version) && (loader === ANY || i.loader === loader))

  }, [shelf.installs, matching, kind, loader])

  const years = [...new Set(families.map((f) => f.versions[0].date.getFullYear()))]

  const [year, setYear] = useState<number>()
  const asked = useRef<number>(undefined)
  const drift = () => (asked.current = undefined)

  const sink = () => {

    const el = scroller.current!
    const range = el.scrollHeight - el.clientHeight
    const edge = el.getBoundingClientRect().top + 60
    const rows = [...el.querySelectorAll<HTMLElement>("[data-year]")]
    const atEnd = range > 0 && el.scrollTop >= range - 2
    const row = atEnd ? rows.at(-1) : rows.find((r) => r.getBoundingClientRect().bottom > edge)

    setYear(asked.current ?? (row && Number(row.dataset.year)))

  }

  useEffect(sink, [families])

  const jump = (y: number, behavior: ScrollBehavior) => {

    asked.current = y
    setYear(y)
    scroller.current?.querySelector(`[data-year="${y}"]`)?.scrollIntoView({ behavior, block: "start" })

  }

  const top = () => (drift(), scroller.current?.scrollTo({ top: 0 }))

  return (
    <main className="versions">
      <div className="bar">
        <div className="tabs" role="group" aria-label="Version type">
          {KINDS.map(([k, name]) => (
            <button key={k} aria-pressed={k === kind} onClick={() => (setKind(k), top())}>
              {name} <small>{matching.filter((v) => v.kind === k).length}</small>
            </button>
          ))}
        </div>
        <label className="search">
          <Search />
          <input value={query} onChange={(e) => (setQuery(e.target.value), top())} placeholder="Search versions" spellCheck={false} />
        </label>
        <Menu label="Mod loader" value={loader} options={FILTERS} onChange={(l) => (setLoader(l), top())} glyph={(l) => <LoaderIcon name={l} />} />
      </div>
      <div className="depth" ref={scroller} onScroll={sink} onWheel={drift} onKeyDown={drift} onPointerDown={drift}>
        {years.length > 1 && <Rail years={years} current={year} onJump={jump} />}
        <div className="water">
          {installs.length > 0 && <Installed {...shelf} installs={installs} />}
          {families.map((f) => (
            <Row key={f.name} family={f} selected={selected} onChoose={onChoose} />
          ))}
          {!families.length && (
            <p className="empty">
              Nothing here matches.{" "}
              <button onClick={() => (setQuery(""), setLoader(ANY))}>Clear filters</button>
            </p>
          )}
        </div>
      </div>
    </main>
  )
}