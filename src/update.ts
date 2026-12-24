import { invoke } from "@tauri-apps/api/core"
import { useCallback, useEffect, useState } from "react"

const EVERY = 4 * 60 * 60 * 1000

export type Renewal = {
  ready?: string,
  fresh: boolean,
  busy: boolean,
  look: () => void,
  install: () => void,
}

export function useUpdate(auto: boolean | undefined, onNotify: (text: string) => void): Renewal {

  const [ready, setReady] = useState<string>()
  const [fresh, setFresh] = useState(false)
  const [busy, setBusy] = useState(false)

  const find = useCallback(async () => {

    const version = await invoke<string | null>("find_update")

    setReady(version ?? undefined)
    setFresh(!version)

  }, [])

  useEffect(() => {

    if (!auto) return

    const quiet = () => void find().catch(() => { })
    const timer = setInterval(quiet, EVERY)

    quiet()

    return () => clearInterval(timer)

  }, [auto, find])

  const act = async (job: () => Promise<unknown>) => {

    setBusy(true)
    await job().catch((e) => onNotify(String(e)))
    setBusy(false)

  }

  return { ready, fresh, busy, look: () => act(find), install: () => act(() => invoke("install_update")) }

}