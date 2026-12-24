import { DROPS, type Version } from "./catalog"

export type Theme = {
  top: string,
  side: string,
  deep: string,
  tone: string,
  tint?: string,
  under?: string,
}

const MEADOW: Theme = { top: "grass_block_top", side: "dirt", deep: "stone", tone: "#866043", tint: "#91bd59" }

const THEMES: Record<string, Theme> = {
  "26.4": { top: "snow", side: "packed_ice", deep: "blue_ice", tone: "#8db4fa" },
  "26.3": { top: "orange_poplar_leaves", side: "poplar_log", deep: "podzol_top", tone: "#5c4427", under: "#8f3a12" },
  "26.2": { top: "sulfur", side: "cinnabar", deep: "cinnabar_bricks", tone: "#a8504f" },
  "26.1": { top: "grass_block_top", side: "hay_block_side", deep: "hay_block_side", tone: "#a68a16", tint: "#91bd59" },
  "1.21.11": { top: "grass_block_top", side: "sandstone", deep: "cut_sandstone", tone: "#d8cb9b", tint: "#bfb755" },
  "1.21.9": { top: "oxidized_copper", side: "cut_copper", deep: "copper_block", tone: "#c06c50" },
  "1.21.6": { top: "white_wool", side: "light_blue_wool", deep: "light_blue_wool", tone: "#3aafd9" },
  "1.21.5": { top: "birch_leaves", side: "birch_log", deep: "dirt", tone: "#d9d7d2", tint: "#80a755" },
  "1.21.4": { top: "pale_moss_block", side: "pale_oak_log", deep: "resin_bricks", tone: "#584d4b" },
  "1.21.2": { top: "yellow_wool", side: "brown_wool", deep: "brown_wool", tone: "#724728" },
  "1.21": { top: "cut_copper", side: "tuff_bricks", deep: "polished_tuff", tone: "#62675f" },
  "1.20.5": { top: "red_sand", side: "terracotta", deep: "yellow_terracotta", tone: "#985e43" },
  "1.20": { top: "cherry_leaves", side: "cherry_log", deep: "cherry_planks", tone: "#e5abc3" },
  "1.19": { top: "sculk", side: "deepslate", deep: "deepslate_tiles", tone: "#505052" },
  "1.18": { top: "moss_block", side: "stone", deep: "deepslate", tone: "#7e7e7e" },
  "1.17": { top: "amethyst_block", side: "calcite", deep: "smooth_basalt", tone: "#dfe0dc" },
  "1.16": { top: "crimson_nylium", side: "netherrack", deep: "blackstone", tone: "#622626" },
  "1.15": { top: "honeycomb_block", side: "bee_nest_side", deep: "oak_log", tone: "#c4964d" },
  "1.14": { top: "hay_block_top", side: "oak_planks", deep: "cobblestone", tone: "#a2834f" },
  "1.13": { top: "brain_coral_block", side: "prismarine", deep: "dark_prismarine", tone: "#639c97" },
  "1.12": { top: "yellow_concrete", side: "magenta_concrete", deep: "light_blue_concrete", tone: "#a9309f" },
  "1.11": { top: "red_wool", side: "dark_oak_planks", deep: "cobblestone", tone: "#432b14" },
  "1.10": { top: "snow", side: "magma", deep: "magma", tone: "#8e3f1f" },
  "1.9": { top: "purpur_block", side: "end_stone", deep: "end_stone_bricks", tone: "#dbde9e" },
  "1.8": { top: "sponge", side: "prismarine_bricks", deep: "dark_prismarine", tone: "#63ab9e" },
  "1.7.2": { top: "podzol_top", side: "dirt", deep: "stone", tone: "#866043" },
  "1.5": { top: "redstone_block", side: "quartz_block_side", deep: "quartz_block_side", tone: "#ece6df" },
  "1.4.2": { top: "black_wool", side: "pumpkin_side", deep: "mossy_cobblestone", tone: "#c47318" },
}

const BY_DROP = new Map(Object.entries(DROPS).map(([id, drop]) => [drop, THEMES[id]]))

export const themeOf = (version?: Version) => (version?.drop && BY_DROP.get(version.drop)) || MEADOW