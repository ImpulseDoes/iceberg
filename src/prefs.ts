import { createContext, useContext } from "react"
import type { Loader } from "./catalog"

export type Prefs = {
  memory: number,
  window: string,
  after: string,
  java: string,
  args: string,
  loader: Loader,
  betas: boolean,
  minecraft: boolean,
  scale: string,
  blur: "Off" | "Light" | "Normal" | "Strong",
  motion: boolean,
  parallax: boolean,
  classic: boolean,
  discord: boolean,
  share: string,
  ice: boolean,
  updates: boolean,
}

export type Machine = {
  values: Prefs,
  defaults: Prefs,
  ram: number,
  folder: string,
  cache: number,
  version: string,
}

export const BLUR: Record<Prefs["blur"], string> = { Off: "0px", Light: "0.2vw", Normal: "0.42vw", Strong: "0.9vw" }
export const SCALES = ["75%", "90%", "100%", "115%", "130%"]
export const Preferences = createContext<Prefs | undefined>(undefined)
export const usePrefs = () => useContext(Preferences)