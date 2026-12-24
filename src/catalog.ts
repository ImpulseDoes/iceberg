import bundled from "./bundled.json"

const CDN = "https://launchercontent.mojang.com"

const byRelease = (files: Record<string, string>) => Object.fromEntries(Object.entries(files).map(([path, url]) => [path.slice(path.lastIndexOf("/") + 1, -".webp".length), url]))

const KEY_ART = byRelease(import.meta.glob<string>("./assets/*.webp", { eager: true, import: "default", query: "?url" }))
const THUMBS = byRelease(import.meta.glob<string>("./assets/thumbs/*.webp", { eager: true, import: "default", query: "?url" }))
const FOCUS: Record<string, string> = { "1.9": "50% 0%" }

export const DROPS: Record<string, string> = {
  "26.4": "Deep Freeze",
  "26.3": "Wilderness Bound",
  "26.2": "Chaos Cubed",
  "26.1": "Tiny Takeover",
  "1.21.11": "Mounts of Mayhem",
  "1.21.9": "The Copper Age",
  "1.21.6": "Chase the Skies",
  "1.21.5": "Spring to Life",
  "1.21.4": "The Garden Awakens",
  "1.21.2": "Bundles of Bravery",
  "1.21": "Tricky Trials",
  "1.20.5": "Armored Paws",
  "1.20": "Trails & Tales",
  "1.19": "The Wild Update",
  "1.18": "Caves & Cliffs: Part II",
  "1.17": "Caves & Cliffs: Part I",
  "1.16": "Nether Update",
  "1.15": "Buzzy Bees",
  "1.14": "Village & Pillage",
  "1.13": "Update Aquatic",
  "1.12": "World of Color",
  "1.11": "Exploration Update",
  "1.10": "Frostburn Update",
  "1.9": "Combat Update",
  "1.8": "Bountiful Update",
  "1.7.2": "The Update that Changed the World",
  "1.6.1": "Horse Update",
  "1.5": "Redstone Update",
  "1.4.2": "Pretty Scary Update",
  "1.0": "Adventure Update",
}

export type Kind = "release" | "snapshot" | "old_beta" | "old_alpha"
export type Loader = "Vanilla" | "Fabric" | "Quilt" | "NeoForge" | "Forge" | "Iceberg"
export const LOADERS: Loader[] = ["Vanilla", "Fabric", "Quilt", "NeoForge", "Forge", "Iceberg"]

const FORGED = [1, 6, 1]
const ICE = new Set(Object.keys(bundled))

export const usual = (game: string, loader: Loader) => (loader === "Vanilla" ? game : `${game} ${loader}`)

export type Art = {
  url: string,
  thumb: string,
  focus?: string,
  soft?: boolean,
}

export type Version = {
  id: string,
  kind: Kind,
  date: Date,
  family: string,
  drop?: string,
  about?: string,
  art?: Art,
  loaders: Loader[],
}

export type Raw = {
  manifest: { latest: { release: string }, versions: { id: string, type: Kind, releaseTime: string }[] },
  notes: { entries: { version: string, shortText?: string, image: { url: string } }[] } | null,
  fabric: { version: string }[] | null,
  quilt: { version: string }[] | null,
  forge: { promos: Record<string, string> } | null,
  neoforge: { versions: string[] } | null,
}

const releaseFamily = (id: string) => id.split(".").slice(0, 2).join(".")

function oldFamily(id: string) {

  if (id.startsWith("b")) return `Beta ${id.slice(1).split(/[._]/).slice(0, 2).join(".")}`
  if (id.startsWith("a")) return `Alpha ${id.slice(1).split(/[._]/).slice(0, 2).join(".")}`
  if (id.startsWith("inf")) return "Infdev"
  if (id.startsWith("c")) return "Classic"

  return "Pre-classic"

}

function neoforgeGame(v: string): string | null {

  const core = v.split("+")[0].split("-")[0].split(".").map(Number)

  if (core.some(Number.isNaN) || core[0] < 20) return null

  if (core[0] >= 26) return core[2] ? `${core[0]}.${core[1]}.${core[2]}` : `${core[0]}.${core[1]}`

  return core[1] ? `1.${core[0]}.${core[1]}` : `1.${core[0]}`

}

function forgeable(id: string) {

  const parts = id.split(".").map(Number)
  const at = FORGED.findIndex((n, i) => (parts[i] ?? 0) !== n)

  return at < 0 || (parts[at] ?? 0) > FORGED[at]

}

export function buildCatalog(raw: Raw) {

  const fabric = new Set(raw.fabric?.map((v) => v.version))
  const quilt = new Set(raw.quilt?.map((v) => v.version))
  const forge = new Set(Object.keys(raw.forge?.promos ?? {}).map((k) => k.replace(/-(latest|recommended)$/, "")).filter(forgeable))
  const neo = new Set(raw.neoforge?.versions.filter((v) => !v.includes("+")).map(neoforgeGame))
  const notes = new Map(raw.notes?.entries.map((e) => [e.version, { image: CDN + e.image.url, text: e.shortText?.replace(/\s+/g, " ").trim() }]))

  const list = raw.manifest.versions
    .map((v) => ({ id: v.id, kind: v.type, date: new Date(v.releaseTime) }))
    .sort((a, b) => +b.date - +a.date)

  let upcoming: Version | undefined
  const target = new Map<Version, Version>()

  const versions = list.map((v) => {

    const loaders: Loader[] = ["Vanilla"]

    if (fabric.has(v.id)) loaders.push("Fabric")
    if (quilt.has(v.id)) loaders.push("Quilt")
    if (neo.has(v.id)) loaders.push("NeoForge")
    if (forge.has(v.id)) loaders.push("Forge")
    if (ICE.has(v.id)) loaders.push("Iceberg")

    const out: Version = { ...v, family: "", loaders }

    if (v.kind === "release") {

      out.family = releaseFamily(v.id)
      upcoming = out

    } else if (v.kind === "snapshot") {

      const named = v.id.match(/^(\d+\.\d+)(\.\d+)?[- ]/)?.[1]

      out.family = named ?? upcoming?.family ?? "Upcoming"

      if (upcoming?.family === out.family) target.set(out, upcoming)

    } else out.family = oldFamily(v.id)

    return out

  })

  const seen = new Map<string, { art?: Art, drop?: string, about?: string }>()

  for (const v of versions.toReversed()) {

    if (v.kind !== "release") continue

    const s = seen.get(v.family) ?? {}
    const key = KEY_ART[v.id] ? v.id : !s.art && KEY_ART[v.family] ? v.family : undefined
    const note = notes.get(v.id)

    if (key) s.art = { url: KEY_ART[key], thumb: THUMBS[key] ?? KEY_ART[key], focus: FOCUS[key] }

    if (DROPS[v.id]) {

      s.drop = DROPS[v.id]
      s.about = note?.text

    }

    seen.set(v.family, s)

    v.drop = s.drop
    v.about = s.about ?? note?.text
    v.art = s.art ?? (note ? { url: note.image, thumb: note.image, soft: true } : undefined)

  }

  for (const [snapshot, release] of target) {

    snapshot.art = release.art
    snapshot.drop = release.drop
    snapshot.about = release.about

  }

  return { versions, latest: raw.manifest.latest.release }

}

export type Family = {
  name: string,
  drop?: string,
  art?: Art,
  versions: Version[],
}

export function groupFamilies(versions: Version[]): Family[] {

  const map = new Map<string, Family>()

  for (const v of versions) {

    let f = map.get(v.family)

    if (!f) map.set(v.family, (f = { name: v.family, drop: DROPS[v.family], art: v.art, versions: [] }))

    f.drop ??= v.drop
    f.versions.push(v)

  }

  return [...map.values()]

}