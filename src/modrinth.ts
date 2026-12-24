import packs from "./bundled.json"
import { usual, type Loader, type Version } from "./catalog"

const API = "https://api.modrinth.com/v2"
const IRIS = "YL57xq9U"
const CERA = "z4ctq7MO"
const AT_ONCE = 12
const KEEP = 60
const FRESH = 10 * 60 * 1000
const ORNITHE = new Set(["1.8.9"])
const BUNDLED: Record<string, { project: string }[] | undefined> = packs

export type Kind = "mod" | "resourcepack" | "shader"

export type Hit = {
  project_id: string,
  slug: string,
  title: string,
  description: string,
  author: string,
  downloads: number,
  icon_url: string | null,
  color?: number | null,
  gallery?: string[],
  featured_gallery?: string | null,
}

export type Found = {
  hits: Hit[],
  total: number,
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
  gallery: { url: string, raw_url?: string, featured: boolean, title: string | null }[],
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
  off?: boolean,
  before?: { version: string, number: string },
}

export type Loose = {
  file: string,
  off: boolean,
  sha512: string,
}

export type Review = {
  current: Map<string, Build>,
  found: Map<string, Build>,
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

const seen = new Map<string, Found>()

export async function search({ facets, ...rest }: { facets: string[][], query?: string, offset: number, limit: number }, signal?: AbortSignal): Promise<Found> {

  const q = `${new URLSearchParams({ facets: JSON.stringify(facets), ...Object.fromEntries(Object.entries(rest).map(([k, v]) => [k, `${v}`])) })}`
  const known = seen.get(q)

  if (known) return known

  const { hits, total_hits: total } = await get<{ hits: Hit[], total_hits: number }>(`/search?${q}`, signal)

  seen.set(q, { hits, total })

  if (seen.size > KEEP) seen.delete(seen.keys().next().value!)

  return { hits, total }

}

const asked = new Map<string, Promise<unknown>>()

function once<T>(path: string) {

  const known = asked.get(path) as Promise<T> | undefined

  if (known) return known

  const next = get<T>(path)

  asked.set(path, next)
  next.then(() => setTimeout(() => asked.delete(path), FRESH), () => asked.delete(path))

  return next

}

export const getProject = (id: string) => once<Project>(`/project/${id}`)
export const getBuilds = (project: string, games?: string[]) => once<Build[]>(`/project/${project}/version?include_changelog=false${games ? `&game_versions=${list([...games].sort())}` : ""}`)

export const platform = ({ game, loader }: Target) => (loader === "Iceberg" ? (ORNITHE.has(game) ? "ornithe" : "fabric") : loader.toLowerCase())
const accepted = (target: Target) => (target.loader === "Quilt" ? ["quilt", "fabric"] : [platform(target)])

export const bundles = (project: string, { game, loader }: Target) => loader === "Iceberg" && !!BUNDLED[game]?.some((b) => b.project === project)

export const bundled = ({ game, loader }: Target) => (loader === "Iceberg" ? (BUNDLED[game]?.map((b) => b.project) ?? []) : [])

export function chosen(instances: Instance[], { game, loader }: Target, instance?: string) {

  if (instance) return instances.find((i) => i.id === instance)

  const id = usual(game, loader).toLowerCase().replace(/[^a-z0-9.]+/g, "-")
  const fitting = instances.filter((i) => !i.own && i.game === game && i.loader === loader)

  return fitting.find((i) => i.id === id) ?? fitting[0]

}

export function fits(build: Build, kind: Kind, target: Target) {

  if (!build.game_versions.includes(target.game)) return false

  return kind === "mod" ? accepted(target).some((l) => build.loaders.includes(l)) : kind === "resourcepack" || target.loader !== "Vanilla"

}

export function best(builds: Build[], kind: Kind, target: Target) {

  const all = builds.filter((b) => fits(b, kind, target))
  const native = kind === "mod" ? all.filter((b) => b.loaders.includes(platform(target))) : all
  const pool = native.length ? native : all

  return pool.find((b) => b.version_type === "release") ?? pool[0]

}

export function pack(build: Build, title: string, kind: Kind) {

  const file = build.files.find((f) => f.primary) ?? build.files[0]

  return { project: build.project_id, version: build.id, number: build.version_number, title, kind, file: file.filename, url: file.url, sha512: file.hashes.sha512 }

}

const list = (ids: string[]) => encodeURIComponent(JSON.stringify(ids))
const faces = new Map<string, Hit>()
const reviews = new Map<string, Review>()

export async function looks(projects: string[]) {

  const missing = projects.filter((id) => !faces.has(id))

  if (missing.length) for (const p of await get<(Omit<Hit, "project_id" | "author"> & { id: string })[]>(`/projects?ids=${list(missing)}`)) faces.set(p.id, { ...p, project_id: p.id, author: "" })

  return new Map(faces)

}

export async function review(instance: Instance, betas: boolean): Promise<Review> {

  const key = [instance.id, betas, ...instance.content.map((c) => c.version)].join()
  const known = reviews.get(key)

  if (known || !instance.content.length) return known ?? { current: new Map(), found: new Map() }

  const current = new Map((await get<Build[]>(`/versions?ids=${list(instance.content.map((c) => c.version))}`)).map((b) => [b.id, b]))
  const found = new Map<string, Build>()
  const queue = [...instance.content]

  const work = async () => {

    for (let c = queue.shift(); c; c = queue.shift()) {

      const now = current.get(c.version)
      const loaders = c.kind === "mod" ? `&loaders=${list(accepted(instance))}` : ""
      const all = await get<Build[]>(`/project/${c.project}/version?include_changelog=false&game_versions=${list([instance.game])}${loaders}`)
      const loose = now ? now.version_type !== "release" : betas
      const newer = all.filter((b) => (loose || b.version_type === "release") && (!now || Date.parse(b.date_published) > Date.parse(now.date_published)))
      const next = best(newer, c.kind, instance)

      if (next && next.id !== c.version) found.set(c.project, next)

    }

  }

  await Promise.all(Array.from({ length: AT_ONCE }, work))
  reviews.set(key, { current, found })

  return { current, found }

}

export async function identify(strays: Loose[]): Promise<Content[]> {

  const r = await fetch(`${API}/version_files`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ hashes: strays.map((s) => s.sha512), algorithm: "sha512" }) })

  if (!r.ok) throw new Error(`Modrinth answered with error ${r.status}.`)

  const builds: Record<string, Build> = await r.json()
  const known = strays.filter((s) => builds[s.sha512])
  const titles = await looks(known.map((s) => builds[s.sha512].project_id))

  return known.map(({ file, sha512 }) => {

    const { id, project_id: project, version_number: number } = builds[sha512]

    return { project, version: id, number, title: titles.get(project)?.title ?? file, kind: "mod", file }

  })

}

export async function gather(build: Build, title: string, kind: Kind, instance: Instance) {

  const chosen = new Map<string, { build: Build, kind: Kind }>([[build.project_id, { build, kind }]])
  const present = new Set(instance.content.map((c) => c.project))
  const iris = kind === "shader" && build.loaders.includes("iris") && instance.loader !== "Forge"
  const engine = { project_id: platform(instance) === "ornithe" ? CERA : IRIS, version_id: null, dependency_type: "required" }
  const queue = [iris ? { ...build, dependencies: [...build.dependencies, engine] } : build]

  while (queue.length) {

    for (const need of queue.shift()!.dependencies) {

      if (need.dependency_type !== "required") continue

      const pinned = need.version_id ? await get<Build>(`/version/${need.version_id}`).catch(() => undefined) : undefined
      const project = need.project_id ?? pinned?.project_id

      if (!project || chosen.has(project) || present.has(project) || bundles(project, instance)) continue

      const found = pinned && fits(pinned, "mod", instance) ? pinned : best(await getBuilds(project, [instance.game]), "mod", instance)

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

  return [...chosen].map(([project, { build: b, kind: k }]) => ({ ...pack(b, titles.get(project) ?? project, k), project }))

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