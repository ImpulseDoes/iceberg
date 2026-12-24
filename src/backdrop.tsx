import { useEffect, useRef, useState } from "react"
import type { Art } from "./catalog"
import { useDrift } from "./drift"
import { Mark } from "./icons"

function Scene({ art, onSettle }: { art?: Art, onSettle: () => void }) {

  return (
    <div className={art?.soft ? "scene soft" : "scene"} onAnimationEnd={onSettle}>
      {art ? <img src={art.url} style={{ objectPosition: art.focus }} alt="" /> : <Mark />}
    </div>
  )

}

const GLARE = 98
const lit = new Map<string, string>()

function expose(img: HTMLImageElement, url: string) {

  if (lit.has(url)) return

  const c = document.createElement("canvas").getContext("2d", { willReadFrequently: true })!
  const [w, h] = [32, 18]

  try {

    c.drawImage(img, 0, 0, w, h)

    const { data } = c.getImageData(0, 0, w, h)
    const light = Array.from({ length: w * h }, (_, i) => 0.3 * data[i * 4] + 0.59 * data[i * 4 + 1] + 0.11 * data[i * 4 + 2]).sort((a, b) => b - a)
    const top = light.slice(0, 12)
    const peak = top.reduce((a, b) => a + b) / top.length

    lit.set(url, Math.min(0.8, GLARE / peak).toFixed(2))
    img.parentElement!.style.setProperty("--lit", lit.get(url)!)

  } catch { }

}

export function Backdrop({ art, deep, drift }: { art?: Art, deep: boolean, drift: boolean }) {

  const root = useRef<HTMLDivElement>(null)
  const url = art?.url ?? ""
  const [scenes, setScenes] = useState([{ url, art }])

  useDrift(root, drift && !deep)

  useEffect(() => {

    setScenes((s) => (s.at(-1)!.url === url ? s : [s.at(-1)!, { url, art }]))

  }, [url, art])

  const [under, setUnder] = useState({ deep, layers: [art] })
  const [settled, setSettled] = useState(false)
  const last = under.layers.at(-1)

  if (deep !== under.deep || (deep && last?.url !== art?.url))
    setUnder({ deep, layers: !deep ? under.layers : !under.deep || last?.url === art?.url ? [art] : [last, art] })

  return (
    <div className="backdrop" ref={root} aria-hidden="true" data-under={deep && settled ? "" : undefined}>
      {scenes.map((s) => (
        <Scene key={s.url} art={s.art} onSettle={() => setScenes((all) => (all.at(-1)!.url === s.url ? all.slice(-1) : all))} />
      ))}
      {(deep || settled) && (
        <div className="deep" data-on={deep ? "" : undefined} onTransitionEnd={(e) => e.target === e.currentTarget && setSettled(deep)}>
          {under.layers.map((a, i) => (
            <div key={a?.url ?? ""} className={`layer${a?.soft ? " soft" : ""}${i ? " over" : ""}`} style={{ "--lit": a && lit.get(a.thumb) } as React.CSSProperties}>
              {a ? (
                <>
                  <img src={a.thumb} style={{ objectPosition: a.focus }} alt="" />
                  <img className="blur" src={a.thumb} style={{ objectPosition: a.focus }} alt="" onLoad={(e) => expose(e.currentTarget, a.thumb)} />
                </>
              ) : (
                <Mark />
              )}
            </div>
          ))}
        </div>
      )}
    </div>
  )
}