import { invoke } from "@tauri-apps/api/core"
import { useEffect, useRef, useState } from "react"
import { Person } from "./icons"

type Account = {
  id: string,
  name: string,
  skin: string | null,
}

function Head({ skin }: { skin: string | null }) {

  if (!skin) return <Person />

  return <i className="head" style={{ backgroundImage: `url("${skin}"), url("${skin}")` }} />

}

export function Profile() {

  const [account, setAccount] = useState<Account | null>(null)
  const [open, setOpen] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string>()
  const attempt = useRef(0)

  useEffect(() => {

    const mine = attempt.current

    const show = (a: Account | null) => mine === attempt.current && setAccount(a)

    invoke<Account | null>("account").then((a) => {

      show(a)

      if (a) return invoke<Account | null>("refresh_account").then(show)

    }).catch(() => { })

  }, [])

  const signIn = async () => {

    const mine = ++attempt.current

    setError(undefined)
    setBusy(true)

    try {

      const next = await invoke<Account | null>("sign_in")

      if (mine === attempt.current) setAccount(next)

    } catch (e) {

      if (mine === attempt.current) setError(String(e))

    }

    if (mine === attempt.current) setBusy(false)

  }

  const cancel = () => {

    attempt.current++
    setBusy(false)
    invoke("cancel_sign_in")

  }

  const signOut = () => {

    attempt.current++
    invoke("sign_out").then(() => setAccount(null), (e) => setError(String(e)))

  }

  const label = account?.name ?? "Sign in"

  return (
    <>
      <button className="who" popoverTarget="profile" aria-expanded={open} aria-label={account ? `Account: ${label}` : label} data-hint={label} data-hint-side="bottom">
        <Head skin={account?.skin ?? null} />
      </button>
      <div popover="auto" id="profile" className="profile" role="dialog" aria-label="Account" onToggle={(e) => setOpen(e.newState === "open")}>
        <div className="self">
          <Head skin={account?.skin ?? null} />
          <div>
            <h2>{account?.name ?? "Not signed in"}</h2>
            <p>{account ? "Minecraft: Java Edition" : busy ? "Finish signing in in your browser." : "Use the Microsoft account you own Minecraft on."}</p>
          </div>
        </div>
        {error && <p className="error" role="alert">{error}</p>}
        {account ? (
          <button className="secondary" onClick={signOut}>
            Sign out
          </button>
        ) : busy ? (
          <button className="secondary" onClick={cancel}>
            Cancel
          </button>
        ) : (
          <button className="primary" onClick={signIn}>
            Sign in with Microsoft
          </button>
        )}
      </div>
    </>
  )
}