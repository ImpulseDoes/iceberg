import { invoke } from "@tauri-apps/api/core"
import { useEffect, useState } from "react"
import { Back, Trash } from "./icons"
import { gather, get, identify, looks, pack, review, type Build, type Content, type Hit, type Instance, type Kind, type Loose, type Review } from "./modrinth"
import { usePrefs } from "./prefs"

type Props = {
  instance?: Instance,
  query: string,
  opened?: string,
  onOpen: (hit: Hit, kind: Kind) => void,
  onChange: () => Promise<void>,
  onNotify: (text: string) => void,
}

const KINDS = { mod: "Mods", resourcepack: "Resource packs", shader: "Shaders" }
const reason = (e: unknown) => (e instanceof TypeError ? "Couldn't reach Modrinth. Check your connection and try again." : e instanceof Error ? e.message : String(e))
const bare = (file: string) => file.replace(/\.jar$/, "")

export function Mine({ instance, query, opened, onOpen, onChange, onNotify }: Props) {

  const betas = usePrefs()?.betas ?? true
  const [strays, setStrays] = useState<Loose[]>([])
  const [faces, setFaces] = useState(new Map<string, Hit>())
  const [news, setNews] = useState<Review>()
  const [failed, setFailed] = useState(false)
  const [attempt, setAttempt] = useState(0)
  const [busy, setBusy] = useState<string>()
  const [sure, setSure] = useState<string>()
  const id = instance?.id
  const content = instance?.content ?? []
  const state = content.map((c) => c.version).join()

  const sweep = async () => {

    if (!id) return

    const found = await invoke<Loose[]>("loose_mods", { id })
    const known = found.length ? await identify(found).catch(() => []) : []

    if (known.length) {

      await invoke("adopt_mods", { id, items: known })
      await onChange()

      return setStrays(await invoke<Loose[]>("loose_mods", { id }))

    }

    setStrays(found)

  }

  useEffect(() => {

    sweep().catch(() => { })

  }, [id])

  useEffect(() => {

    if (!instance) return

    let live = true

    setFailed(false)
    looks(instance.content.map((c) => c.project)).then((all) => live && setFaces(all), () => { })
    review(instance, betas).then((next) => live && setNews(next), () => live && setFailed(true))

    return () => { live = false }

  }, [id, state, betas, attempt])

  const work = async (key: string, job: () => Promise<string | undefined>) => {

    setBusy(key)

    try {

      const said = await job()

      if (said) onNotify(said)

    } catch (e) {

      onNotify(reason(e))

    }

    await onChange()
    setBusy(undefined)

  }

  const put = async (to: Instance, c: Content, build: Build) => invoke<Instance>("add_content", { id: to.id, items: await gather(build, c.title, c.kind, to) })

  const fresh = content.filter((c) => news?.found.get(c.project) && news.found.get(c.project)!.id !== c.version)

  const update = (c: Content) => work(c.project, async () => {

    const next = news!.found.get(c.project)!

    await put(instance!, c, next)

    return `${c.title} updated to ${next.version_number}`

  })

  const all = () => work("all", async () => {

    let now = instance!
    let done = 0
    let wrong = ""

    for (const c of fresh) {

      try {

        now = await put(now, c, news!.found.get(c.project)!)
        done++

      } catch (e) {

        wrong ||= `${c.title}: ${reason(e)}`

      }

    }

    return wrong ? `${done} of ${fresh.length} updated. ${wrong}` : `${done} updated`

  })

  const back = (c: Content) => work(c.project, async () => {

    const build = await get<Build>(`/version/${c.before!.version}`)

    await invoke("add_content", { id, items: [pack(build, c.title, c.kind)] })

    return `${c.title} is back to ${build.version_number}`

  })

  const flip = (file: string, on: boolean, c?: Content) => work(file, async () => {

    await invoke("toggle_mod", { id, file, on })

    if (!c) return sweep().then(() => undefined)
    if (on) return

    const needy = content.filter((o) => !o.off && o !== c && news?.current.get(o.version)?.dependencies.some((d) => d.dependency_type === "required" && d.project_id === c.project))

    if (needy.length) return `${needy.map((o) => o.title).join(", ")} won't work without ${c.title}`

  })

  const drop = (key: string, job: () => Promise<unknown>) => {

    if (sure !== key) return setSure(key)

    setSure(undefined)
    work(key, async () => void (await job()))

  }

  const bin = (key: string, name: string, job: () => Promise<unknown>) => (
    <button className={sure === key ? "bin sure" : "bin"} disabled={!!busy} aria-label={sure === key ? `Really remove ${name}?` : `Remove ${name}`} data-hint={sure === key ? "Click again to remove" : "Remove"} onBlur={() => setSure(undefined)} onClick={() => drop(key, job)}>
      <Trash />
    </button>
  )

  const wanted = query.trim().toLowerCase()
  const shown = (name: string) => name.toLowerCase().includes(wanted)

  const row = (c: Content) => {

    const face = faces.get(c.project)
    const next = fresh.includes(c) && news!.found.get(c.project)!

    return (
      <li key={c.project} data-off={c.off ? "" : undefined}>
        <button className="entry" aria-pressed={opened === c.project} disabled={!face} onClick={() => face && onOpen(face, c.kind)}>
          {face?.icon_url ? <img src={face.icon_url} alt="" loading="lazy" /> : <i />}
          <span>
            <b>{c.title}</b>
            <small>{next ? `${c.number} → ${next.version_number}` : c.number}</small>
          </span>
        </button>
        {next && (
          <button className="secondary" disabled={!!busy} onClick={() => update(c)}>
            {busy === c.project ? "Updating" : "Update"}
          </button>
        )}
        {c.before && (
          <button className="bin" disabled={!!busy} aria-label={`Go back to ${c.before.number}`} data-hint={`Back to ${c.before.number}`} onClick={() => back(c)}>
            <Back />
          </button>
        )}
        {bin(c.project, c.title, () => invoke("remove_content", { id, project: c.project }))}
        {c.kind === "mod" && <button className="switch" role="switch" aria-checked={!c.off} aria-label={c.title} disabled={!!busy} onClick={() => flip(c.file, !!c.off, c)} />}
      </li>
    )

  }

  if (!content.length && !strays.length) return <p className="empty">Nothing added yet. What you install from the other tabs shows up here.</p>

  const groups = (["mod", "resourcepack", "shader"] as const).map((kind) => [kind, content.filter((c) => c.kind === kind && shown(c.title)).sort((a, b) => a.title.localeCompare(b.title))] as const)
  const others = strays.filter((s) => shown(s.file))

  return (
    <div className="mine">
      <div className="sum">
        <p>
          {failed ? (
            <>
              Couldn't check for updates. <button onClick={() => setAttempt(attempt + 1)}>Try again</button>
            </>
          ) : !news ? "Checking for updates" : fresh.length ? `${fresh.length} update${fresh.length > 1 ? "s" : ""} ready` : "Everything is up to date"}
        </p>
        {fresh.length > 0 && (
          <button className="primary" disabled={!!busy} onClick={all}>
            {busy === "all" ? "Updating" : "Update all"}
          </button>
        )}
      </div>
      {groups.map(([kind, list]) => list.length > 0 && (
        <section key={kind}>
          <h3>{KINDS[kind]}</h3>
          <ul>{list.map(row)}</ul>
        </section>
      ))}
      {others.length > 0 && (
        <section>
          <h3>Added by hand</h3>
          <ul>
            {others.map((s) => (
              <li key={s.file} data-off={s.off ? "" : undefined}>
                <div className="entry">
                  <i />
                  <span>
                    <b>{bare(s.file)}</b>
                    <small>Not on Modrinth, so Iceberg can't update it</small>
                  </span>
                </div>
                {bin(s.file, s.file, () => invoke("delete_mod", { id, file: s.file }).then(sweep))}
                <button className="switch" role="switch" aria-checked={!s.off} aria-label={s.file} disabled={!!busy} onClick={() => flip(s.file, s.off)} />
              </li>
            ))}
          </ul>
        </section>
      )}
      {wanted && !others.length && groups.every(([, list]) => !list.length) && <p className="empty">Nothing you added matches.</p>}
    </div>
  )
}