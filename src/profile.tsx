import { invoke } from "@tauri-apps/api/core"
import { useEffect, useRef, useState } from "react"
import { Microsoft, Person } from "./icons"

type Account = {
  id: string,
  name: string,
  skin: string | null,
}

function Head({ skin }: { skin: string | null }) {

  if (!skin) return <Person />

  return <i className="head" style={{ backgroundImage: `url("${skin}"), url("${skin}")` }} />

}

export function useProfile() {

  const [account, setAccount] = useState<Account | null>(null)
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

  return { account, busy, error, signIn, cancel, signOut }

}

export type Self = ReturnType<typeof useProfile>

export function Who({ account, open, onOpen }: { account: Account | null, open: boolean, onOpen: () => void }) {

  const label = account?.name ?? "Sign in"

  return (
    <button className="who" aria-current={open ? "page" : undefined} aria-label={account ? `Account: ${label}` : label} data-hint={label} data-hint-side="bottom" onClick={onOpen}>
      <Head skin={account?.skin ?? null} />
    </button>
  )

}

export function Profile({ account, busy, error, signIn, cancel, signOut }: Self) {

  return (
    <main className="self">
      <Head skin={account?.skin ?? null} />
      <h1>{account?.name ?? (busy ? "Finish in your browser" : "Sign in to play")}</h1>
      <p>{account ? "Minecraft: Java Edition" : busy ? "The Microsoft sign-in page is open there" : "Use the Microsoft account you own Minecraft on"}</p>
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
          <Microsoft />
          Sign in with Microsoft
        </button>
      )}
      {error && <p className="error" role="alert">{error}</p>}
    </main>
  )
}