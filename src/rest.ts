import { invoke } from "@tauri-apps/api/core"

const QUIET = 20000

export function rest() {

  let last = Date.now()
  let resting = false

  const set = (on: boolean) => {

    resting = on
    invoke("rest", { on }).catch(() => { })

  }

  const stir = () => {

    last = Date.now()

    if (resting) set(false)

  }

  for (const type of ["pointermove", "pointerdown", "wheel", "keydown", "focus"]) addEventListener(type, stir, { passive: true, capture: true })

  setInterval(() => !resting && Date.now() - last > QUIET && set(true), 5000)

}