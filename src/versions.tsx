import { useEffect, useMemo, useRef, useState } from "react"
import { groupFamilies, LOADERS, type Family, type Kind, type Version } from "./catalog"
import { Dive } from "./dive"
import { Chevron, LoaderIcon, Mark, Search } from "./icons"
import { Installed, type Install, type Shelf } from "./installed"
import { Menu } from "./menu"
import { Rail } from "./rail"
import { Tags } from "./tags"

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
  shelf: Shelf,
  classic: boolean,
  drift: boolean,
}

function Row({ family, selected, onChoose }: { family: Family, selected: string, onChoose: Props["onChoose"] }) {

  const [peek, setPeek] = useState<Version>()
  const art = (peek ?? family.versions[0]).art

  return (
    <section className="family" data-year={family.versions[0].date.getFullYear()}>
      <div className="thumb">{art ? <img src={art.thumb} style={{ objectPosition: art.focus }} alt="" loading="lazy" decoding="async" /> : <Mark />}</div>
      <div>
        <h2>{family.name}</h2>
        <p>{peek ? `${peek.id}, ${day(peek.date)}` : (family.drop ?? day(family.versions[0].date))}</p>
        <Tags family={family} selected={selected} onPeek={setPeek} onChoose={onChoose} />
      </div>
    </section>
  )

}

export function Versions({ versions, selected, onChoose, shelf, classic, drift: sway }: Props) {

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

    const el = scroller.current

    if (!el) return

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

  const rows = useMemo(() => families.map((f) => <Row key={`${kind} ${f.name}`} family={f} selected={selected} onChoose={onChoose} />), [families, kind, selected, onChoose])
  const tall = !query.trim() && loader === ANY
  const dive = () => scroller.current?.querySelector(".family")?.scrollIntoView({ behavior: "smooth", block: "start" })
  const top = () => (drift(), scroller.current?.scrollTo({ top: 0 }))

  const aim = useMemo(() => {

    const q = query.trim().toLowerCase()
    const wanted = q || selected

    return Math.max(0, families.findIndex((f) => f.name.toLowerCase() === wanted || f.versions.some((v) => v.id.toLowerCase() === wanted.toLowerCase())))

  }, [families, query, selected])

  const empty = !families.length && (
    <p className="empty">
      Nothing here matches.{" "}
      <button onClick={() => (setQuery(""), setLoader(ANY))}>Clear filters</button>
    </p>
  )

  return (
    <main className={classic ? "versions" : "versions diving"}>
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
      {classic ? (
        <div className="depth" ref={scroller} onScroll={sink} onWheel={drift} onKeyDown={drift} onPointerDown={drift}>
          {years.length > 1 && <Rail years={years} current={year} onJump={jump} />}
          <div className="water">
            {installs.length > 0 && <Installed {...shelf} installs={installs} tall={tall} />}
            {installs.length > 0 && tall && (
              <button className="dive" onClick={dive}>
                All versions
                <Chevron />
              </button>
            )}
            {rows}
            {empty}
          </div>
        </div>
      ) : (
        <>
          <Dive families={families} aim={aim} scope={`${kind} ${loader} ${query.trim()}`} selected={selected} shelf={{ ...shelf, installs }} drift={sway} onChoose={onChoose} />
          {empty}
        </>
      )}
    </main>
  )
}