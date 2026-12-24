const Svg = ({ d, size = 18 }: { d: string, size?: number }) => (
  <svg width={size} height={size} viewBox="0 0 18 18" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinejoin="miter" aria-hidden>
    <path d={d} />
  </svg>
)

export const Minimize = () => <Svg d="M4 9.5h10" />
export const Maximize = () => <Svg d="M4.5 4.5h9v9h-9z" />
export const Close = () => <Svg d="M4.5 4.5l9 9M13.5 4.5l-9 9" />
export const Chevron = () => <Svg d="M4.5 7l4.5 4.5L13.5 7" size={16} />
export const Arrow = () => <Svg d="M3.5 9h10.5M10 4.5L14.5 9 10 13.5" size={16} />
export const Plus = () => <Svg d="M9 3.5v11M3.5 9h11" />
export const Down = () => <Svg d="M9 3v8.5M5 8l4 4 4-4M3.5 15h11" size={16} />
export const Check = () => <Svg d="M3.5 9.5l3.5 3.5 7.5-8" size={16} />
export const Search = () => <Svg d="M12 12l3.5 3.5M7.8 13a5.2 5.2 0 1 0 0-10.4 5.2 5.2 0 0 0 0 10.4z" />
export const External = () => <Svg d="M7 4.5H4v9.5h9.5v-3M9.5 4h4.5v4.5M14 4L8 10" size={16} />

const Line = ({ children }: { children: React.ReactNode }) => (
  <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
    {children}
  </svg>
)

export const Pencil = () => (
  <Line>
    <path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497zM15 5l4 4" />
  </Line>
)

export const Copy = () => (
  <Line>
    <rect width="14" height="14" x="8" y="8" rx="2" />
    <path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2" />
  </Line>
)

export const Blank = () => (
  <Line>
    <rect width="18" height="18" x="3" y="3" rx="2" />
    <path d="M8 12h8M12 8v8" />
  </Line>
)

export const Back = () => (
  <Line>
    <path d="M9 14L4 9l5-5M4 9h10.5a5.5 5.5 0 0 1 0 11H11" />
  </Line>
)

export const Box = () => (
  <Line>
    <path d="M12 3l8 4.5v9L12 21l-8-4.5v-9zM12 12l8-4.5M12 12v9M12 12L4 7.5" />
  </Line>
)

export const Folder = () => (
  <Line>
    <path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" />
  </Line>
)

export const Trash = () => (
  <Line>
    <path d="M10 11v6M14 11v6M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6M3 6h18M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />
  </Line>
)

export const Dots = () => (
  <svg width="36" height="36" viewBox="0 0 36 36" fill="currentColor" aria-hidden>
    <path className="side" d="M6 18h6v3.5a1.5 1.5 0 0 1-1.5 1.5h-3A1.5 1.5 0 0 1 6 21.5zM15 18h6v3.5a1.5 1.5 0 0 1-1.5 1.5h-3a1.5 1.5 0 0 1-1.5-1.5zM24 18h6v3.5a1.5 1.5 0 0 1-1.5 1.5h-3a1.5 1.5 0 0 1-1.5-1.5z" />
    <path d="M7.5 14h3a1.5 1.5 0 0 1 1.5 1.5V19H6v-3.5A1.5 1.5 0 0 1 7.5 14zM16.5 14h3a1.5 1.5 0 0 1 1.5 1.5V19h-6v-3.5a1.5 1.5 0 0 1 1.5-1.5zM25.5 14h3a1.5 1.5 0 0 1 1.5 1.5V19h-6v-3.5a1.5 1.5 0 0 1 1.5-1.5z" />
  </svg>
)

export const Mark = ({ className = "mark", weight = 26 }: { className?: string, weight?: number }) => (
  <svg viewBox="96 27 320 489" className={className} fill="none" strokeWidth={weight} strokeMiterlimit="8" aria-hidden>
    <path className="tip" d="M126.4 191L232.92 52.52L302.52 143L325.6 113L385.6 191Z" />
    <path className="body" d="M118.15 237L143.31 311L177.31 292.3L212.67 396.3L242.67 379.8L273.81 471.37L319.73 336.3L353.73 355L393.85 237Z" />
  </svg>
)

export const Block = () => (
  <svg width="36" height="36" viewBox="0 0 36 36" fill="currentColor" stroke="currentColor" strokeWidth="2" strokeLinejoin="round" aria-hidden>
    <path d="M18 4L29 9.5L18 15L7 9.5Z" />
    <path className="side" d="M6 13.5L16 18.5V31L6 26ZM30 13.5L20 18.5V31L30 26Z" />
  </svg>
)

const ICE = ["..#..", ".##.#", "#####"]
const SEA = ["#####", ".###.", ".##..", "..#.."]

const blocks = (rows: string[], top: number) => rows.flatMap((row, y) =>
  [...row].map((c, x) => c === "#" && <rect key={`${x},${y}`} x={x * 9} y={top + y * 9} width="7" height="7" rx="1.5" />),
)

export const Blocks = () => (
  <svg width="44" height="66" viewBox="0 0 44 66" aria-hidden>
    <g className="ice">{blocks(ICE, 0)}</g>
    <g className="sea">{blocks(SEA, 31)}</g>
  </svg>
)

const LOGOS = import.meta.glob<string>("./assets/loaders/*.webp", { eager: true, import: "default", query: "?url" })
const GRASS = ["gGggGgggGg", "GggGggGggg", "gdGgdgGdgG", "dddGddddgd", "dDddddDddd", "ddddDddddD", "DdddddddDd", "ddDddDdddd", "dddddddDdd", "dDddDddddD"]
const SOIL: Record<string, string> = { g: "#79b84f", G: "#5f9d3c", d: "#8d623f", D: "#70492c" }

export function LoaderIcon({ name }: { name: string }) {

  const logo = LOGOS[`./assets/loaders/${name.toLowerCase()}.webp`]

  if (logo) return <img className="loader" src={logo} alt="" />
  if (name === "Iceberg") return <Mark className="loader" weight={40} />

  return (
    <svg className="loader" width="20" height="20" viewBox="0 0 20 20" shapeRendering="crispEdges" aria-hidden>
      {name === "Vanilla"
        ? GRASS.flatMap((row, y) => [...row].map((c, x) => <rect key={`${x},${y}`} x={x * 2} y={y * 2} width="2" height="2" fill={SOIL[c]} />))
        : [2, 11].flatMap((x) => [2, 11].map((y) => <rect key={`${x},${y}`} x={x} y={y} width="7" height="7" fill="currentColor" />))}
    </svg>
  )

}

export const Sliders = () => (
  <svg width="20" height="20" viewBox="0 0 20 20" fill="currentColor" aria-hidden>
    <path className="side" d="M1 5h18v2H1zM1 13h18v2H1z" />
    <rect className="knob" x="11" y="3" width="6" height="6" rx="1.5" />
    <rect className="knob low" x="3" y="11" width="6" height="6" rx="1.5" />
  </svg>
)

export const Gear = () => (
  <svg width="20" height="20" viewBox="0 0 20 20" fill="currentColor" aria-hidden>
    <path className="side" d="M8 1h4v3H8zM8 16h4v3H8zM1 8h3v4H1zM16 8h3v4h-3z" />
    <path fillRule="evenodd" d="M4 4h12v12H4zM7.5 7.5v5h5v-5z" />
  </svg>
)

export const Microsoft = () => (
  <svg width="18" height="18" viewBox="0 0 18 18" aria-hidden>
    <path fill="#f25022" d="M0 0h8.5v8.5H0z" />
    <path fill="#7fba00" d="M9.5 0H18v8.5H9.5z" />
    <path fill="#00a4ef" d="M0 9.5h8.5V18H0z" />
    <path fill="#ffb900" d="M9.5 9.5H18V18H9.5z" />
  </svg>
)

export const Person = () => (
  <svg className="person" width="20" height="20" viewBox="0 0 20 20" fill="currentColor" aria-hidden>
    <path className="side" d="M5 12h10v2h3v5H2v-5h3z" />
    <rect x="5" y="1" width="10" height="9.5" rx="1.5" />
  </svg>
)