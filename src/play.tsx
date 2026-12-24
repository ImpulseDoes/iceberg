import type { Pick } from "./app"

export type Step = {
  stage: "Checking" | "Downloading" | "Installing" | "Optimising" | "Starting" | "Playing",
  percent: number | null,
}

export type Run = Step & Pick

export function Play({ pick, run, onLaunch }: { pick: Pick, run?: Run, onLaunch: () => void }) {

  const mine = run?.id === pick.id && run.loader === pick.loader && run.instance === pick.instance ? run : undefined
  const loading = mine?.percent != null

  return (
    <button className="primary play" disabled={!!mine} data-stage={mine?.stage} style={loading ? { "--done": `${mine.percent}%` } as React.CSSProperties : undefined} onClick={onLaunch}>
      {mine ? `${mine.stage}${loading ? ` ${mine.percent}%` : ""}` : "Launch"}
    </button>
  )
}