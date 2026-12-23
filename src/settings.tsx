import { invoke } from "@tauri-apps/api/core"
import { useEffect, useState } from "react"
import { Menu } from "./menu"

type Values = {
  memory: number,
  window: string,
  after: string,
  minecraft: boolean,
}

type State = {
  values: Values,
  ram: number,
  folder: string,
}

type Props = {
  onRescan: () => void,
  onError: (text: string) => void,
}

const STEP = 512
const WINDOWS = ["854 × 480", "1280 × 720", "1600 × 900", "1920 × 1080", "Fullscreen"]
const AFTER = ["Keep Iceberg open", "Minimize Iceberg", "Close Iceberg"]
const gb = (mb: number) => `${mb / 1024} GB`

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

export function Settings({ onRescan, onError }: Props) {

  const [state, setState] = useState<State>()

  useEffect(() => {

    invoke<State>("settings").then(setState, (e) => onError(String(e)))

  }, [])

  if (!state) return <main className="settings" />

  const { values, ram, folder } = state
  const most = Math.max(2048, ram - 2048)

  const edit = (next: Partial<Values>) => setState({ ...state, values: { ...values, ...next } })
  const save = (next: Values) => invoke("save_settings", { values: next }).catch((e) => onError(String(e)))

  const change = (next: Partial<Values>) => {

    edit(next)

    return save({ ...values, ...next })

  }

  return (
    <main className="settings">
      <section>
        <h2>Game</h2>
        <div>
          <Line name="Memory" about={`This PC has ${gb(ram)}.`}>
            <div className="memory">
              <input
                type="range"
                aria-label="Memory"
                aria-valuetext={gb(values.memory)}
                min={1024}
                max={most}
                step={STEP}
                value={values.memory}
                style={{ "--fill": `${((values.memory - 1024) / (most - 1024)) * 100}%` } as React.CSSProperties}
                onChange={(e) => edit({ memory: Number(e.target.value) })}
                onPointerUp={() => save(values)}
                onKeyUp={() => save(values)}
              />
              <output>{gb(values.memory)}</output>
            </div>
          </Line>
          <Line name="Window size" about="How big the game opens.">
            <Menu label="Window size" value={values.window} options={WINDOWS} onChange={(window) => change({ window })} />
          </Line>
          <Line name="When the game starts" about="What happens to this window.">
            <Menu label="When the game starts" value={values.after} options={AFTER} onChange={(after) => change({ after })} />
          </Line>
        </div>
      </section>
      <section>
        <h2>Files</h2>
        <div>
          <Line name="Iceberg folder" about={folder}>
            <button className="secondary" onClick={() => invoke("open_folder").catch((e) => onError(String(e)))}>
              Open folder
            </button>
          </Line>
          <Line name="Official launcher" about="Also show the versions installed in .minecraft.">
            <button
              className="switch"
              role="switch"
              aria-checked={values.minecraft}
              aria-label="Show versions from the official launcher"
              onClick={() => change({ minecraft: !values.minecraft }).then(onRescan)}
            />
          </Line>
        </div>
      </section>
    </main>
  )
}