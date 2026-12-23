import { useEffect, useState } from "react"
import type { Art } from "./catalog"
import { Mark } from "./icons"

function Scene({ art }: { art?: Art }) {

  return (
    <div className={art?.soft ? "scene soft" : "scene"}>
      {art ? <img src={art.url} style={{ objectPosition: art.focus }} alt="" /> : <Mark />}
    </div>
  )

}

const GLARE = 98

function expose(img: HTMLImageElement) {

  const c = document.createElement("canvas").getContext("2d", { willReadFrequently: true })!
  const [w, h] = [32, 18]

  try {

    c.drawImage(img, 0, 0, w, h)

    const { data } = c.getImageData(0, 0, w, h)
    const light = Array.from({ length: w * h }, (_, i) => 0.3 * data[i * 4] + 0.59 * data[i * 4 + 1] + 0.11 * data[i * 4 + 2]).sort((a, b) => b - a)
    const top = light.slice(0, 12)
    const peak = top.reduce((a, b) => a + b) / top.length

    img.parentElement!.style.setProperty("--lit", Math.min(0.8, GLARE / peak).toFixed(2))

  } catch { }

}

export function Backdrop({ art, deep }: { art?: Art, deep: boolean }) {

  const url = art?.url ?? ""
  const [scenes, setScenes] = useState([{ url, art }])

  useEffect(() => {

    setScenes((s) => (s.at(-1)!.url === url ? s : [s.at(-1)!, { url, art }]))

  }, [url, art])

  const [under, setUnder] = useState({ deep, layers: [art] })
  const last = under.layers.at(-1)

  if (deep !== under.deep || (deep && last?.url !== art?.url))
    setUnder({ deep, layers: !deep ? under.layers : !under.deep || last?.url === art?.url ? [art] : [last, art] })

  return (
    <div className="backdrop" aria-hidden="true">
      {scenes.map((s) => (
        <Scene key={s.url} art={s.art} />
      ))}
      <div className="deep" data-on={deep ? "" : undefined}>
        {under.layers.map((a, i) => (
          <div key={a?.url ?? ""} className={`layer${a?.soft ? " soft" : ""}${i ? " over" : ""}`}>
            {a ? (
              <>
                <img src={a.thumb} style={{ objectPosition: a.focus }} alt="" />
                <img className="blur" src={a.thumb} style={{ objectPosition: a.focus }} alt="" onLoad={(e) => expose(e.currentTarget)} />
              </>
            ) : (
              <Mark />
            )}
          </div>
        ))}
      </div>
    </div>
  )
}