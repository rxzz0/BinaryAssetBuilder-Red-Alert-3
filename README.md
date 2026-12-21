# BinaryAssetBuilder Red Alert 3

A native Windows compiler and packager for the Command & Conquer: Red Alert 3 Mod SDK. It compiles AptUI, global and static XML, art, audio, and map overrides. It also merges precompiled assets, fixes linked streams, and creates BIG archives.

## Install

You need 64-bit Windows, the Red Alert 3 Mod SDK with Bibber's SDK Expansion installed, and an installed copy of Red Alert 3 for stock game references.

- If you use Mod Studio, run the [Rust Mod Studio installer](https://github.com/rxzz0/RustModStudio/releases/tag/setup). It installs Studio, the compiler, make-big.exe for BIG packing, and SDK Art placeholders.
- To install just the compiler, download `BinaryAssetBuilderRA3.exe` from the [compiler release](https://github.com/rxzz0/BinaryAssetBuilder-Red-Alert-3/releases/latest) and copy it to the SDK's `Tools` folder.
- To install just the Art placeholders, download [Art.zip](https://github.com/rxzz0/BinaryAssetBuilder-Red-Alert-3/releases/tag/art-placeholders) and extract it into the SDK root. Its `Art` folder merges with the SDK's existing one.

The compiler runs alongside the original EA tools. Studio launches it as a separate executable.

## Run from the command line

Open PowerShell in your SDK root. Replace the mod name and game data path in the example with your own.

```powershell
.\Tools\BinaryAssetBuilderRA3.exe --version
.\Tools\BinaryAssetBuilderRA3.exe --help
.\Tools\BinaryAssetBuilderRA3.exe compile-static-sdk .\Mods\MyMod\Data\Mod.xml --sdk-root . --output .\BuiltMods --game-data 'C:\Games\Command and Conquer Red Alert 3\Data'
```

## Work in progress

Map building is still in development. Byte-for-byte parity with the EA compiler is verified on specific fixtures and builds. Map streams and texture compression still have known differences. For a compatibility report, include the compiler version, the failing step, and the relevant log lines. Share only files you have permission to publish.

## Build from source

On Windows with Rust stable and the Visual Studio C++ Build Tools, run `cargo build --locked --release`. Run `cargo test --locked` to test the compiler.

## Credits and license

- Engineering — Rxzz0
- Design — Rxzz0, Gamezerve, and Mavtor
- Testing — Rxzz0, Gamezerve, Mavtor, Chrishabis, and Master Purple

Thanks to Bibber for the original SDK Expansion. The code is licensed under the [MIT License](LICENSE).
