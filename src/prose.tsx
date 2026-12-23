import { openUrl } from "@tauri-apps/plugin-opener"
import DOMPurify from "dompurify"
import { marked } from "marked"
import { useLayoutEffect, useRef } from "react"

const HOSTS = ["cdn.modrinth.com", "cdn-raw.modrinth.com", "i.imgur.com", "i.postimg.cc", "github.com", "raw.githubusercontent.com", "user-images.githubusercontent.com"]

function clean(text: string) {

  const page = DOMPurify.sanitize(marked.parse(text, { async: false, gfm: true }), {
    RETURN_DOM_FRAGMENT: true,
    FORBID_TAGS: ["style", "form", "input", "button", "select", "textarea", "video", "audio", "svg", "math"],
    FORBID_ATTR: ["style", "class", "id", "name", "srcset", "popover", "popovertarget"],
  })!

  for (const img of page.querySelectorAll("img")) {

    const src = URL.parse(img.getAttribute("src") ?? "")

    if (src?.protocol !== "https:" || !HOSTS.includes(src.host)) img.remove()
    else img.loading = "lazy"

  }

  for (const el of [...page.querySelectorAll("a, p, center, h1, h2, h3, h4, li")].reverse()) {

    if (!el.textContent?.trim() && !el.querySelector("img, hr")) el.remove()

  }

  return page

}

export function Prose({ text }: { text: string }) {

  const root = useRef<HTMLDivElement>(null)

  useLayoutEffect(() => {

    root.current!.replaceChildren(clean(text))

  }, [text])

  const follow = (e: React.MouseEvent) => {

    const link = (e.target as Element).closest("a")

    if (!link || e.button === 2) return

    e.preventDefault()

    const url = URL.parse(link.getAttribute("href") ?? "", "https://modrinth.com")

    if (url?.protocol === "https:") openUrl(url.href)

  }

  return <div className="prose" ref={root} onClick={follow} onAuxClick={follow} onError={(e) => (e.target as Element).remove()} />

}