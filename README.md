<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo/iceberg-logo-dark.svg">
  <img src="assets/logo/iceberg-logo.svg" alt="Iceberg" height="96">
</picture>

**A clean Minecraft launcher & client for Windows and later Linux**

All Minecraft versions, major mod loaders and Modrinth in one place

<img src="src/assets/loaders/fabric.webp" alt="Fabric" title="Fabric" height="28">&nbsp;&nbsp;&nbsp;
<img src="src/assets/loaders/quilt.webp" alt="Quilt" title="Quilt" height="28">&nbsp;&nbsp;&nbsp;
<img src="src/assets/loaders/neoforge.webp" alt="NeoForge" title="NeoForge" height="28">&nbsp;&nbsp;&nbsp;
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="src/assets/loaders/forge.webp">
  <img src="assets/readme/forge-light.webp" alt="Forge" title="Forge" height="28">
</picture>

<br><br>

<img src="assets/readme/home.webp" alt="Iceberg home screen" width="100%">

</div>

> [!IMPORTANT]
> Iceberg is still in early development. Expect bugs and missing features

## Every version, from alpha to the latest release

Whether you're looking for an old alpha build, a snapshot or the latest release, they're all here

<img src="assets/readme/versions.webp" alt="Minecraft version selector" width="100%">

## Modrinth, right inside Iceberg

Browse mods, resource packs and shaders without opening your browser

<img src="assets/readme/browse.webp" alt="Browsing Modrinth projects" width="100%">

## Create an instance in two clicks

Found something you want to install? Add it to an existing instance or create a new one right there

Required dependencies are installed automatically. If you install Iris, you'll also get Sodium. Iceberg also checks downloaded files against Modrinth's checksums

<img src="assets/readme/instance.webp" alt="Creating a new instance" width="100%">

## Your files

Iceberg keeps everything in one folder, so your instances and settings are easy to find

```text
%APPDATA%\.iceberg
├─ instances\
├─ versions\
├─ cache\
├─ settings.json
└─ account.json
```

Iceberg never modifies your existing `.minecraft` folder. If another application already uses `.iceberg`, Iceberg will use `.iceberg-client` instead

## Getting started

To run Iceberg locally, you'll need:

- [Bun](https://bun.sh)
- [Rust](https://rustup.rs)
- [Tauri's Windows prerequisites](https://tauri.app/start/prerequisites/)

```bash
git clone https://github.com/ImpulseDoes/iceberg.git
cd iceberg
bun install
bun dev
```

## Credits

Minecraft version data and artwork come from [Mojang](https://www.minecraft.net) and the [Minecraft Wiki](https://minecraft.wiki/w/Key_art)

Mods, resource packs and shaders are provided by [Modrinth](https://modrinth.com)

Mod loader logos belong to their respective projects: [Fabric](https://fabricmc.net), [Quilt](https://quiltmc.org), [NeoForge](https://neoforged.net) and [Forge](https://minecraftforge.net)

<div align="center">

<br>

<img src="assets/logo/iceberg-mark.svg" alt="" height="40">

<sub>Iceberg is an unofficial Minecraft project and is not affiliated with Mojang or Microsoft.</sub>

</div>