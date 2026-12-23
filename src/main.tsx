import "@fontsource-variable/lexend"
import "./style.css"
import { createRoot } from "react-dom/client"
import { App } from "./app"
import { rest } from "./rest"

const EDITING = "acvxyz"

addEventListener("contextmenu", (e) => e.preventDefault())

addEventListener("keydown", (e) => {

  if (e.altKey) return

  const shortcut = e.ctrlKey && e.key.length === 1 && !EDITING.includes(e.key.toLowerCase())

  if (shortcut || /^F\d+$/.test(e.key)) e.preventDefault()

})

rest()

createRoot(document.getElementById("root")!).render(<App />)