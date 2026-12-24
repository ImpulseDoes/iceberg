import bundled from "./bundled.json"
import { usual, type Loader, type Version } from "./catalog"

const API = "https://api.modrinth.com/v2"
const IRIS = { project_id: "YL57xq9U", version_id: null, dependency_type: "required" }
const BUNDLED: Record<string, { project: string }[] | undefined> = bundled

export type Kind = "mod" | "resourcepack" | "shader"

export type Hit = {
  project_id: string,
  slug: string,
  title: string,
  description: string,
  author: string,
  downloads: number,
  icon_url: string | null,
}

type Side = "required" | "optional" | "unsupported" | "unknown"

export type Project = {
  id: string,
  title: string,
  body: string,
  client_side: Side,
  server_side: Side,
  game_versions: string[],
  loaders: string[],
  license: { id: string, name: string } | null,
  followers: number,
  updated: string,
  issues_url: string | null,
  source_url: string | null,
  wiki_url: string | null,
  discord_url: string | null,
  gallery: { url: string, title: string | null }[],
}

export type Build = {
  id: string,
  project_id: string,
  name: string,
  version_number: string,
  version_type: "release" | "beta" | "alpha",
  date_published: string,
  game_versions: string[],
  loaders: string[],
  files: { url: string, filename: string, primary: boolean, hashes: { sha512: string } }[],
  dependencies: { project_id: string | null, version_id: string | null, dependency_type: string }[],
}

export type Content = {
  project: string,
  version: string,
  number: string,
  title: string,
  kind: Kind,
  file: string,
}

export type Instance = {
  id: string,
  name: string,
  game: string,
  loader: Loader,
  own: boolean,
  content: Content[],
}

export type Target = Pick<Instance, "game" | "loader">

export async function get<T>(path: string, signal?: AbortSignal): Promise<T> {

  const r = await fetch(API + path, { signal })

  if (!r.ok) throw new Error(`Modrinth answered with error ${r.status}.`)

  return r.json()

}

export const getBuilds = (project: string, signal?: AbortSignal) => get<Build[]>(`/project/${project}/version?include_changelog=false`, signal)

export const platform = (loader: Loader) => (loader === "Iceberg" ? "fabric" : loader.toLowerCase())
const accepted = (loader: Loader) => (loader === "Quilt" ? ["quilt", "fabric"] : [platform(loader)])

export const bundles = (project: string, { game, loader }: Target) => loader === "Iceberg" && !!BUNDLED[game]?.some((b) => b.project === project)

export function chosen(instances: Instance[], { game, loader }: Target, instance?: string) {

  if (instance) return instances.find((i) => i.id === instance)

  const id = usual(game, loader).toLowerCase().replace(/[^a-z0-9.]+/g, "-")
  const fitting = instances.filter((i) => !i.own && i.game === game && i.loader === loader)

  return fitting.find((i) => i.id === id) ?? fitting[0]

}

export function fits(build: Build, kind: Kind, { game, loader }: Target) {

  if (!build.game_versions.includes(game)) return false

  return kind === "mod" ? accepted(loader).some((l) => build.loaders.includes(l)) : kind === "resourcepack" || loader !== "Vanilla"

}

export function best(builds: Build[], kind: Kind, target: Target) {

  const all = builds.filter((b) => fits(b, kind, target))
  const native = kind === "mod" ? all.filter((b) => b.loaders.includes(platform(target.loader))) : all
  const pool = native.length ? native : all

  return pool.find((b) => b.version_type === "release") ?? pool[0]

}

export async function gather(build: Build, title: string, kind: Kind, instance: Instance) {

  const chosen = new Map<string, { build: Build, kind: Kind }>([[build.project_id, { build, kind }]])
  const present = new Set(instance.content.map((c) => c.project))
  const iris = kind === "shader" && build.loaders.includes("iris") && instance.loader !== "Forge"
  const queue = [iris ? { ...build, dependencies: [...build.dependencies, IRIS] } : build]

  while (queue.length) {

    for (const need of queue.shift()!.dependencies) {

      if (need.dependency_type !== "required") continue

      const pinned = need.version_id ? await get<Build>(`/version/${need.version_id}`).catch(() => undefined) : undefined
      const project = need.project_id ?? pinned?.project_id

      if (!project || chosen.has(project) || present.has(project) || bundles(project, instance)) continue

      const found = pinned && fits(pinned, "mod", instance) ? pinned : best(await getBuilds(project), "mod", instance)

      if (!found) {

        const { title: missing } = await get<Project>(`/project/${project}`)

        throw new Error(`${title} needs ${missing}, which has no version for ${instance.game} ${instance.loader}.`)

      }

      chosen.set(project, { build: found, kind: "mod" })
      queue.push(found)

    }

  }

  const others = [...chosen.keys()].filter((id) => id !== build.project_id)
  const named = others.length ? await get<Project[]>(`/projects?ids=${encodeURIComponent(JSON.stringify(others))}`) : []
  const titles = new Map([[build.project_id, title], ...named.map((p): [string, string] => [p.id, p.title])])

  return [...chosen].map(([project, { build: b, kind: k }]) => {

    const file = b.files.find((f) => f.primary) ?? b.files[0]

    return { project, version: b.id, number: b.version_number, title: titles.get(project) ?? project, kind: k, file: file.filename, url: file.url, sha512: file.hashes.sha512 }

  })

}

export function spans(games: string[], versions: Version[]) {

  const order = versions.filter((v) => v.kind === "release").map((v) => v.id).reverse()
  const has = new Set(games)
  const out: string[] = []

  let start: string | undefined

  order.forEach((id, i) => {

    if (!has.has(id)) return

    start ??= id

    if (i + 1 < order.length && has.has(order[i + 1])) return

    out.push(start === id ? id : `${start} – ${id}`)
    start = undefined

  })

  return out.reverse()

}

export function sides({ client_side: client, server_side: server }: Project) {

  if (client === "unknown" || server === "unknown") return undefined
  if (server === "unsupported") return "Client only"
  if (client === "unsupported") return "Server only"
  if (client === "required" && server === "required") return "Client and server"
  if (client === "required") return "Client, optional on the server"
  if (server === "required") return "Server, optional on the client"

  return "Client or server"

}