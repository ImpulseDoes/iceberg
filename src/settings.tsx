import { invoke } from "@tauri-apps/api/core"
import { useEffect, useState } from "react"
import { LOADERS } from "./catalog"
import { LoaderIcon } from "./icons"
import { Menu } from "./menu"
import type { Instance } from "./modrinth"
import { BLUR, SCALES, type Machine, type Prefs } from "./prefs"
import type { Renewal } from "./update"

type Props = {
  machine: Machine,
  update: Renewal,
  instances?: Instance[],
  onChange: (next: Partial<Prefs>) => void,
  onReload: () => void,
  onNotify: (text: string) => void,
}

const LEAST = 1024
const SPARE = 2048
const STEP = 512
const WINDOWS = ["854 × 480", "1280 × 720", "1600 × 900", "1920 × 1080", "Fullscreen"]
const AFTER = ["Hide to tray", "Keep Iceberg open", "Minimize Iceberg", "Close Iceberg"]
const gb = (mb: number) => `${mb / 1024} GB`
const size = (bytes: number) => (bytes < 1e6 ? `${Math.ceil(bytes / 1e3)} KB` : `${(bytes / 1e6).toFixed(1)} MB`)

function Memory({ value, ram, onChange }: { value: number, ram: number, onChange: (memory: number) => void }) {

  const [draft, setDraft] = useState(value)
  const most = Math.max(SPARE, ram - SPARE)

  useEffect(() => setDraft(value), [value])

  const commit = () => draft !== value && onChange(draft)

  return (
    <div className="memory">
      <input
        type="range"
        aria-label="Memory"
        aria-valuetext={gb(draft)}
        min={LEAST}
        max={most}
        step={STEP}
        value={draft}
        style={{ "--fill": `${((draft - LEAST) / (most - LEAST)) * 100}%` } as React.CSSProperties}
        onChange={(e) => setDraft(Number(e.target.value))}
        onPointerUp={commit}
        onKeyUp={commit}
        onBlur={commit}
      />
      <output>{gb(draft)}</output>
    </div>
  )
}

function Group({ name, children }: { name: string, children: React.ReactNode }) {

  return (
    <section>
      <h2>{name}</h2>
      <div>{children}</div>
    </section>
  )
}

function Line({ name, about, children }: { name: string, about: string, children: React.ReactNode }) {

  return (
    <div className="line">
      <div>
        <b>{name}</b>
        <p>{about}</p>
      </div>
      {children}
    </div>
  )
}

function Switch({ label, on, disabled, onChange }: { label: string, on: boolean, disabled?: boolean, onChange: (on: boolean) => void }) {

  return <button className="switch" role="switch" aria-checked={on} aria-label={label} disabled={disabled} onClick={() => onChange(!on)} />

}

export function Settings({ machine, update, instances = [], onChange, onReload, onNotify }: Props) {

  const { values, defaults, ram, folder, cache } = machine
  const [args, setArgs] = useState(values.args)
  const [sure, setSure] = useState(false)
  const source = instances.find((i) => i.id === values.share)
  const fail = (e: unknown) => onNotify(String(e))

  useEffect(() => setArgs(values.args), [values.args])

  const chooseJava = () => invoke<string | null>("choose_java").then((java) => java && onChange({ java }), fail)

  const clear = () => invoke("clear_cache").then(() => {

    onReload()
    onNotify("Cache cleared")

  }, fail)

  const reset = () => {

    if (!sure) return setSure(true)

    setSure(false)
    onChange(defaults)
    onNotify("Settings are back to default")

  }

  return (
    <main className="settings">
      <Group name="Game">
        <Line name="Window size" about="How big the game opens.">
          <Menu label="Window size" value={values.window} options={WINDOWS} onChange={(window) => onChange({ window })} />
        </Line>
        <Line name="When the game starts" about="What happens to this window.">
          <Menu label="When the game starts" value={values.after} options={AFTER} onChange={(after) => onChange({ after })} />
        </Line>
      </Group>
      <Group name="Java">
        <Line name="Memory" about={`This PC has ${gb(ram)}.`}>
          <Memory value={values.memory} ram={ram} onChange={(memory) => onChange({ memory })} />
        </Line>
        <Line name="Java program" about={values.java || "Automatic, matched to the game version."}>
          <div className="pair">
            {values.java && (
              <button className="secondary" onClick={() => onChange({ java: "" })}>
                Automatic
              </button>
            )}
            <button className="secondary" onClick={chooseJava}>
              Choose
            </button>
          </div>
        </Line>
        <Line name="Extra arguments" about="Passed to Java as they are.">
          <input
            aria-label="Extra arguments"
            value={args}
            placeholder="None"
            spellCheck={false}
            onChange={(e) => setArgs(e.target.value)}
            onBlur={() => args.trim() !== values.args && onChange({ args: args.trim() })}
            onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
          />
        </Line>
      </Group>
      <Group name="Versions">
        <Line name="Preferred loader" about="Used until you pick another one for a version.">
          <Menu label="Preferred loader" value={values.loader} options={LOADERS} onChange={(loader) => onChange({ loader })} glyph={(l) => <LoaderIcon name={l} />} />
        </Line>
        <Line name="Beta mods" about="Used when a mod has no full release yet.">
          <Switch label="Beta mods" on={values.betas} onChange={(betas) => onChange({ betas })} />
        </Line>
        <Line name="Official launcher" about="Also show the versions installed in .minecraft.">
          <Switch label="Show versions from the official launcher" on={values.minecraft} onChange={(minecraft) => onChange({ minecraft })} />
        </Line>
      </Group>
      <Group name="Share Profiles">
        <Line name="Game settings" about={source ? "What you change there reaches the other versions. Their own changes stay." : "Pick a version and the others will follow its options and keys."}>
          <Menu label="Copy game settings from" value={source?.id ?? ""} options={["", ...instances.map((i) => i.id)]} onChange={(share) => onChange({ share })} say={(id) => instances.find((i) => i.id === id)?.name ?? "Off"} />
        </Line>
        <Line name="Ice settings" about="Share Ice mods and profiles the same way.">
          <Switch label="Share Ice settings" on={!!source && values.ice} disabled={!source} onChange={(ice) => onChange({ ice })} />
        </Line>
      </Group>
      <Group name="Appearance">
        <Line name="UI scale" about="How big Home and Versions are.">
          <Menu label="UI scale" value={values.scale} options={SCALES} onChange={(scale) => onChange({ scale })} />
        </Line>
        <Line name="Background blur" about="On every page except Home.">
          <Menu label="Background blur" value={values.blur} options={Object.keys(BLUR) as Prefs["blur"][]} onChange={(blur) => onChange({ blur })} />
        </Line>
        <Line name="Animations" about="Turn off for an interface that never moves.">
          <Switch label="Animations" on={values.motion} onChange={(motion) => onChange({ motion })} />
        </Line>
        <Line name="Parallax" about="The Home background shifts a little with your cursor.">
          <Switch label="Parallax" on={values.motion && values.parallax} disabled={!values.motion} onChange={(parallax) => onChange({ parallax })} />
        </Line>
        <Line name="Old menu" about="Bring back the old Home, Versions and Browse screens.">
          <Switch label="Old menu" on={values.classic} onChange={(classic) => onChange({ classic })} />
        </Line>
        <Line name="Discord status" about="Show friends what you play in Iceberg.">
          <Switch label="Discord status" on={values.discord} onChange={(discord) => onChange({ discord })} />
        </Line>
      </Group>
      <Group name="Updates">
        <Line name={`Iceberg ${machine.version}`} about={update.ready ? `Version ${update.ready} is ready. Iceberg restarts to install it.` : update.fresh ? "This is the newest version." : "New versions come from GitHub."}>
          {update.ready ? (
            <button className="primary" disabled={update.busy} onClick={update.install}>
              {update.busy ? "Updating" : "Restart to update"}
            </button>
          ) : (
            <button className="secondary" disabled={update.busy} onClick={update.look}>
              {update.busy ? "Checking" : "Check for updates"}
            </button>
          )}
        </Line>
        <Line name="Automatic updates" about="Download new versions in the background.">
          <Switch label="Automatic updates" on={values.updates} onChange={(updates) => onChange({ updates })} />
        </Line>
      </Group>
      <Group name="Storage">
        <Line name="Iceberg folder" about={folder}>
          <button className="secondary" onClick={() => invoke("open_folder").catch(fail)}>
            Open folder
          </button>
        </Line>
        <Line name="Cache" about={cache ? `Version lists, ${size(cache)}. They download again on the next start.` : "Empty."}>
          <button className="secondary" disabled={!cache} onClick={clear}>
            Clear
          </button>
        </Line>
        <Line name="Default settings" about="Your account and instances stay.">
          <button className="secondary" onClick={reset} onBlur={() => setSure(false)}>
            {sure ? "Yes, reset" : "Reset"}
          </button>
        </Line>
      </Group>
    </main>
  )
}