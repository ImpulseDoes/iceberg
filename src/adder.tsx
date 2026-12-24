import { invoke } from "@tauri-apps/api/core"
import { useEffect, useState } from "react"
import { LOADERS, usual, type Version } from "./catalog"
import { LoaderIcon } from "./icons"
import { Menu } from "./menu"
import { best, bundles, fits, gather, type Build, type Instance, type Kind, type Target } from "./modrinth"

type Props = {
  project: string,
  title: string,
  kind: Kind,
  builds: Build[],
  one: boolean,
  whole: boolean,
  versions: Version[],
  target: Target,
  current?: string,
  onChange: () => void,
  onNotify: (text: string) => void,
}

const NEEDS = { mod: "No version for this", resourcepack: "No version for this", shader: "Needs a mod loader" }

export function Adder({ project, title, kind, builds, one, whole, versions, target, current, onChange, onNotify }: Props) {

  const [instances, setInstances] = useState<Instance[]>()
  const [busy, setBusy] = useState<string>()
  const [error, setError] = useState<string>()
  const [name, setName] = useState<string>()
  const [wanted, setWanted] = useState(target)

  useEffect(() => {

    invoke<Instance[]>("instances").then(setInstances, (e) => setError(String(e)))

  }, [])

  const open = (to: Target) => !!best(builds, kind, to) && !bundles(project, to)
  const known = new Set(builds.flatMap((b) => b.game_versions))
  const games = versions.filter((v) => known.has(v.id) && (v.kind === "release" || v.id === target.game) && v.loaders.some((loader) => open({ game: v.id, loader })))
  const game = games.find((v) => v.id === wanted.game) ?? games[0]
  const loaders = game ? LOADERS.filter((loader) => game.loaders.includes(loader) && open({ game: game.id, loader })) : []
  const loader = loaders.includes(wanted.loader) ? wanted.loader : loaders[0]
  const fresh = game && usual(game.id, loader)

  const work = async (id: string, job: () => Promise<string>) => {

    setBusy(id)
    setError(undefined)

    try {

      onNotify(await job())

    } catch (e) {

      setError(e instanceof TypeError ? "Couldn't reach Modrinth. Check your connection and try again." : e instanceof Error ? e.message : String(e))

    }

    await invoke<Instance[]>("instances").then(setInstances, () => { })
    onChange()
    setBusy(undefined)

  }

  const fill = async (instance: Instance) => {

    const items = await gather(best(builds, kind, instance)!, title, kind, instance)

    await invoke("add_content", { id: instance.id, items })

    const extra = items.length - 1

    return `${title} added to ${instance.name}${extra ? `, with ${extra} required mod${extra > 1 ? "s" : ""}` : ""}`

  }

  const create = () => work("new", async () => {

    const instance = await invoke<Instance>("create_instance", { name: name?.trim() || fresh, game: game.id, loader })

    setName(undefined)

    return fill(instance)

  })

  const drop = (instance: Instance) => work(instance.id, async () => {

    await invoke("remove_content", { id: instance.id, project })

    return `${title} removed from ${instance.name}`

  })

  const row = (i: Instance) => {

    const has = i.content.find((c) => c.project === project)
    const build = best(builds, kind, i)
    const comes = bundles(project, i)
    const swap = has && !comes && build && one && has.version !== build.id

    return (
      <li key={i.id}>
        <LoaderIcon name={i.loader} />
        <div>
          <b>{i.name}</b>
          <small>{has ? `Has ${has.number}` : build ? `${i.game} ${i.loader}` : `${NEEDS[kind]}: ${i.game} ${i.loader}`}</small>
        </div>
        {has && !swap ? (
          <button className="secondary" disabled={!!busy} onClick={() => drop(i)}>
            {busy === i.id ? "Removing" : "Remove"}
          </button>
        ) : (
          <button className="primary" disabled={!!busy || !build || comes} onClick={() => work(i.id, () => fill(i))}>
            {busy === i.id ? "Adding" : comes ? "Bundled" : swap ? "Switch" : "Add"}
          </button>
        )}
      </li>
    )

  }

  const order = (i: Instance) => (bundles(project, i) || !builds.some((b) => fits(b, kind, i)) ? 1 : i.id === current ? -1 : 0)

  return (
    <>
      <div className="pane">
        {instances && !instances.length && <p className="none">You have no instances yet. Name one below and {title} goes straight in.</p>}
        <ul className="instances">{instances && [...instances].sort((a, b) => order(a) - order(b)).map(row)}</ul>
      </div>
      <form
        className="fresh"
        onSubmit={(e) => {

          e.preventDefault()

          if (game && !busy) create()

        }}
      >
        {error && <p className="error" role="alert">{error}</p>}
        <h3>New instance</h3>
        {game ? (
          <>
            <input aria-label="Instance name" value={name ?? ""} placeholder={fresh} maxLength={48} spellCheck={false} onChange={(e) => setName(e.target.value)} />
            <div>
              <Menu label="Game version" value={game.id} options={games.map((v) => v.id)} onChange={(id) => setWanted({ game: id, loader })} />
              <Menu label="Mod loader" value={loader} options={loaders} onChange={(l) => setWanted({ game: game.id, loader: l })} glyph={(l) => <LoaderIcon name={l} />} />
              <button className="primary" disabled={!!busy}>
                {busy === "new" ? "Creating" : "Create and add"}
              </button>
            </div>
          </>
        ) : (
          <p>{whole ? "This has no version Iceberg can install." : "Checking the other versions"}</p>
        )}
      </form>
    </>
  )
}